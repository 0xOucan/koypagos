//! End-to-end over HTTP with a real Postgres. Pey is a local mock that follows its
//! published OpenAPI. Needs TEST_DATABASE_URL (see `make test`).
use alloy::{primitives::{keccak256, U256}, sol_types::SolValue};
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use koy_members_stark::words;
use koy_api::{auth, config::Config, payments, provider::Provider, reveal, util, App};
use reqwest::{Client, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::PgPool;
use standardwebhooks::Webhook;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use wiremock::{matchers::{body_partial_json, header, method, path, path_regex}, Mock, MockServer, ResponseTemplate};

// Dummy values, split so secret scanners do not mistake them for real ones.
const WH: &str = concat!("whsec", "_MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=");
const CLABE: &str = "012180000000000002";

struct T { app: App, url: String, http: Client, pey: MockServer }
struct User { id: String, token: String }

async fn db() -> PgPool {
    let base = std::env::var("TEST_DATABASE_URL").unwrap_or("postgres://koy:koy@127.0.0.1:55432/koy".into());
    let admin = PgPool::connect(&base).await.expect("TEST_DATABASE_URL must point to Postgres");
    let name = util::id("t");
    sqlx::query(&format!("CREATE DATABASE {name}")).execute(&admin).await.unwrap();
    let url = format!("{}/{name}", base.rsplit_once('/').unwrap().0);
    let db = PgPool::connect(&url).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    db
}
async fn start(live: bool) -> T { start_with(live, None).await }
async fn start_with(live: bool, attester: Option<koy_api::attest::Attester>) -> T { start_cfg(live, attester, |_| {}).await }
async fn start_cfg(live: bool, attester: Option<koy_api::attest::Attester>, tweak: impl FnOnce(&mut Config)) -> T {
    let pey = MockServer::start().await;
    let provider = if live { Provider::pey(pey.uri(), "pey_key".into(), WH).unwrap() } else { Provider::demo() };
    let mut cfg = Config {
        bind: String::new(), database_url: String::new(), provider, operator_recipient: None, operator_accounts: vec![], trial_limit_centavos: None, enrollment_centavos: 1,
        issuer_secret: vec![7; 32], attester, relayer: None, trust_proxy: false,
    };
    tweak(&mut cfg);
    let app = App::new(db().await, Arc::new(cfg));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let r = koy_api::router(app.clone()).0;
    tokio::spawn(async move { axum::serve(l, r.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap() });
    T { app, url, http: Client::new(), pey }
}
impl T {
    async fn call(&self, m: Method, p: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let mut r = self.http.request(m.clone(), format!("{}{p}", self.url)).bearer_auth(token).header("idempotency-key", util::id("k"));
        if m != Method::GET { r = r.json(&body); }
        let r = r.send().await.unwrap();
        (r.status(), serde_json::from_str(&r.text().await.unwrap()).unwrap_or(Value::Null))
    }
    async fn post(&self, p: &str, u: &User, body: Value) -> Value {
        let (s, v) = self.call(Method::POST, p, &u.token, body).await;
        assert!(s.is_success(), "{p}: {s} {v}");
        v
    }
    async fn get(&self, p: &str, u: &User) -> Value {
        let (s, v) = self.call(Method::GET, p, &u.token, Value::Null).await;
        assert!(s.is_success(), "{p}: {s} {v}");
        v
    }
    async fn user(&self, seed: u8) -> User {
        let key = SigningKey::from_bytes(&[seed; 32]);
        let (auth_key, enc) = (util::hex(key.verifying_key().as_bytes()), util::hex(&[seed; 32]));
        let (_, c) = self.call(Method::POST, "/auth/challenge", "", json!({ "authKey": auth_key })).await;
        let sign = |m: &str| util::hex(&key.sign(m.as_bytes()).to_bytes());
        let (s, v) = self.call(Method::POST, "/auth/verify", "", json!({
            "challenge": c["challenge"], "signature": sign(c["message"].as_str().unwrap()), "encKey": enc, "encKeySignature": sign(&auth::enc_key_message(&enc)),
        })).await;
        assert_eq!(s, 200, "{v}");
        User { id: v["accountId"].as_str().unwrap().into(), token: v["token"].as_str().unwrap().into() }
    }
    async fn demo_pay(&self, p: &Value, extra: Value) -> StatusCode {
        self.call(Method::POST, &format!("/demo/checkout/{}/pay", p["checkoutToken"].as_str().unwrap()), "", extra).await.0
    }
    async fn activated(&self, seed: u8) -> User {
        let u = self.user(seed).await;
        let p = self.post("/identity/enroll", &u, Value::Null).await;
        assert_eq!(self.demo_pay(&p, json!({})).await, 204);
        u
    }
    async fn merchant(&self, u: &User) -> Value {
        self.post("/merchants", u, json!({ "name": "Tienda Lupita", "clabe": CLABE, "acceptsTerms": true })).await
    }
    /// Live merchant with an ACTIVE Pey account `acct1`, plus a working QR endpoint.
    async fn live_merchant(&self) -> User {
        Mock::given(method("POST")).and(path("/bank-account")).and(header("authorization", "Bearer pey_key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "acct1", "codiStatus": "ACTIVE" }))).mount(&self.pey).await;
        let u = self.user(1).await;
        self.merchant(&u).await;
        u
    }
    async fn qr(&self, id: &str) {
        Mock::given(method("POST")).and(path("/codi/qr")).respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": id, "qrString": "{\"TYP\":20}" }))).up_to_n_times(1).mount(&self.pey).await;
    }
    async fn charge(&self, u: &User, cents: i64) -> Value {
        self.post("/payments", u, json!({ "amountCentavos": cents, "concept": "Venta" })).await
    }
    async fn webhook(&self, body: &Value, secret: &str, ts: i64) -> StatusCode {
        let raw = body.to_string();
        let id = util::id("msg");
        let sig = Webhook::new(secret).unwrap().sign(&id, ts, raw.as_bytes()).unwrap();
        self.http.post(format!("{}/webhooks/pey", self.url)).header("webhook-id", id).header("webhook-timestamp", ts).header("webhook-signature", sig).body(raw).send().await.unwrap().status()
    }
    async fn status(&self, u: &User, p: &Value) -> Value { self.get(&format!("/payments/{}", p["id"].as_str().unwrap()), u).await }
}
fn paid(qr: &str, tx: &str, amount: Value, account: Value) -> Value {
    json!({ "type": "codi.qr.payment_received", "amount": amount, "apiKeyId": "k", "bankAccountId": account, "codiQrId": qr, "concept": "Venta", "datePaid": util::now(),
        "metadata": { "clabe": "000000000000000001", "bankCode": 40012, "externalMetadata": {} }, "numRef": "1", "transactionId": tx })
}

#[tokio::test]
async fn live_charge_is_paid_once_by_a_valid_webhook() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    Mock::given(method("POST")).and(path("/codi/qr")).and(body_partial_json(json!({ "amount": 150.01, "bankAccountId": "acct1" })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": "qr1", "qrString": "QR" }))).expect(1).mount(&t.pey).await;
    let p = t.charge(&u, 15001).await;
    assert_eq!((p["status"].as_str(), p["mode"].as_str(), p["qrString"].as_str()), (Some("PENDING"), Some("live"), Some("QR")));
    // The time left, not a constant: the clock may tick between storing the charge and sending it.
    let sent = t.pey.received_requests().await.unwrap().into_iter().find(|r| r.url.path() == "/codi/qr").unwrap();
    let left = sent.body_json::<Value>().unwrap()["expiration"].as_i64().unwrap();
    assert!((880..=900).contains(&left), "{left}");
    let w = paid("qr1", "tx1", json!(150.01), json!("acct1"));
    assert_eq!(t.webhook(&w, WH, util::now()).await, 204);
    assert_eq!(t.webhook(&w, WH, util::now()).await, 204); // redelivery
    let p = t.status(&u, &p).await;
    assert_eq!((p["status"].as_str(), p["extraPayments"].as_i64(), p["late"].as_bool()), (Some("PAID"), Some(0), Some(false)));
    // A second, different transfer on the same QR is flagged, not swallowed.
    t.webhook(&paid("qr1", "tx2", json!(150.01), json!("acct1")), WH, util::now()).await;
    assert_eq!(t.status(&u, &p).await["extraPayments"], 1);
    assert_eq!(t.get(&format!("/payments/{}/events", p["id"].as_str().unwrap()), &u).await.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn forged_stale_or_altered_webhooks_change_nothing() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    t.qr("qr1").await;
    let p = t.charge(&u, 100).await;
    let w = paid("qr1", "tx1", json!(1), json!("acct1"));
    assert_eq!(t.webhook(&w, concat!("whsec", "_YXR0YWNrZXJhdHRhY2tlcmF0dGFja2VyYXR0YWNrZXI="), util::now()).await, 401);
    assert_eq!(t.webhook(&w, WH, util::now() - 3600).await, 401);
    assert_eq!(t.http.post(format!("{}/webhooks/pey", t.url)).body(w.to_string()).send().await.unwrap().status(), 401);
    assert_eq!(t.status(&u, &p).await["status"], "PENDING");
}

#[tokio::test]
async fn wrong_amount_or_recipient_requires_reconciliation() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    for (n, amount, account, reason) in [(1, json!(0.99), json!("acct1"), "amount_mismatch"), (2, json!(1), json!("evil"), "recipient_mismatch"), (3, json!(1), Value::Null, "recipient_mismatch")] {
        t.qr(&format!("qr{n}")).await;
        let p = t.charge(&u, 100).await;
        t.webhook(&paid(&format!("qr{n}"), &format!("tx{n}"), amount, account), WH, util::now()).await;
        let p = t.status(&u, &p).await;
        assert_eq!((p["status"].as_str(), p["reason"].as_str()), (Some("RECONCILIATION_REQUIRED"), Some(reason)));
    }
}

#[tokio::test]
async fn lost_webhook_is_recovered_and_late_money_is_kept() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    t.qr("qr1").await;
    let p = t.charge(&u, 100).await;
    let id = p["id"].as_str().unwrap();
    // Nothing yet: the charge expires only after the provider says there is no money.
    let empty = Mock::given(method("GET")).and(path("/transaction/codi/qr/qr1")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [], "nextToken": null }))).mount_as_scoped(&t.pey).await;
    sqlx::query("UPDATE payments SET expires_at=$1, next_check_at=0").bind(util::now() - 100).execute(&t.app.db).await.unwrap();
    payments::reconcile_due(&t.app).await.unwrap();
    assert_eq!(t.status(&u, &p).await["status"], "EXPIRED");
    drop(empty);
    Mock::given(method("GET")).and(path("/transaction/codi/qr/qr1")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "nextToken": null, "items": [
        { "id": "txP", "status": "PENDING", "amount": 1, "currency": "MXN" },
        { "id": "tx1", "status": "PAID", "amount": 1, "currency": "MXN", "datePaid": util::now(), "metadata": {} }] }))).mount(&t.pey).await;
    sqlx::query("UPDATE payments SET next_check_at=0").execute(&t.app.db).await.unwrap();
    payments::reconcile_due(&t.app).await.unwrap();
    let p = t.status(&u, &p).await;
    assert_eq!((p["status"].as_str(), p["late"].as_bool()), (Some("PAID"), Some(true)));
    // The webhook finally shows up: still one settlement.
    t.webhook(&paid("qr1", "tx1", json!(1), json!("acct1")), WH, util::now()).await;
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM payment_events WHERE payment_id=$1").bind(id).fetch_one(&t.app.db).await.unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn provider_outage_never_expires_or_duplicates() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    // An ambiguous failure closes the attempt, with no hidden retry.
    let down = Mock::given(method("POST")).and(path("/codi/qr")).respond_with(ResponseTemplate::new(500)).expect(1).mount_as_scoped(&t.pey).await;
    let p = t.charge(&u, 100).await;
    assert_eq!((p["status"].as_str(), p["reason"].as_str()), (Some("FAILED"), Some("provider_unreachable")));
    drop(down);
    // If that invisible QR was paid after all, the metadata still links it.
    let mut w = paid("ghost", "txg", json!(1), json!("acct1"));
    w["metadata"]["externalMetadata"]["koy_payment_id"] = p["id"].clone();
    t.webhook(&w, WH, util::now()).await;
    assert_eq!(t.status(&u, &p).await["status"], "PAID");
    // Lookup outage: do not declare the charge expired.
    t.qr("qr2").await;
    let p = t.charge(&u, 100).await;
    Mock::given(path_regex("^/transaction/")).respond_with(ResponseTemplate::new(503)).mount(&t.pey).await;
    sqlx::query("UPDATE payments SET expires_at=$1, next_check_at=0 WHERE status='PENDING'").bind(util::now() - 100).execute(&t.app.db).await.unwrap();
    payments::reconcile_due(&t.app).await.unwrap();
    assert_eq!(t.status(&u, &p).await["status"], "PENDING");
}

#[tokio::test]
async fn concurrent_requests_create_one_charge_and_one_settlement() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    Mock::given(method("POST")).and(path("/codi/qr")).respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": "qr1", "qrString": "QR" })).set_delay(Duration::from_millis(50))).expect(1).mount(&t.pey).await;
    let send = || t.http.post(format!("{}/payments", t.url)).bearer_auth(&u.token).header("idempotency-key", "same").json(&json!({ "amountCentavos": 100, "concept": "Venta" })).send();
    let (a, b, c) = tokio::join!(send(), send(), send());
    let mut ids = vec![];
    for r in [a, b, c] { ids.push(r.unwrap().json::<Value>().await.unwrap()["id"].clone()); }
    assert!(ids.iter().all(|i| i.is_string() && *i == ids[0]));
    let other = t.http.post(format!("{}/payments", t.url)).bearer_auth(&u.token).header("idempotency-key", "same").json(&json!({ "amountCentavos": 200, "concept": "Venta" })).send().await.unwrap();
    assert_eq!(other.status(), 409);
    let w = paid("qr1", "tx1", json!(1), json!("acct1"));
    tokio::join!(t.webhook(&w, WH, util::now()), t.webhook(&w, WH, util::now()), t.webhook(&w, WH, util::now()));
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM payment_events").fetch_one(&t.app.db).await.unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn pending_bank_accounts_cannot_charge_and_clabe_is_not_stored() {
    let t = start(true).await;
    Mock::given(method("POST")).and(path("/bank-account")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "acct9", "codiStatus": "PENDING" }))).mount(&t.pey).await;
    let u = t.user(1).await;
    let (s, _) = t.call(Method::POST, "/merchants", &u.token, json!({ "name": "Lupita", "acceptsTerms": true })).await;
    assert_eq!(s, 400); // no silent fallback to the operator's account
    let m = t.merchant(&u).await;
    assert_eq!((m["recipientStatus"].as_str(), m["clabeLast4"].as_str()), (Some("PENDING"), Some("0002")));
    let (s, e) = t.call(Method::POST, "/payments", &u.token, json!({ "amountCentavos": 100, "concept": "x" })).await;
    assert_eq!((s, e["error"]["code"].as_str()), (StatusCode::CONFLICT, Some("recipient_not_active")));
    t.webhook(&json!({ "type": "bank.account.updated", "bankAccountId": "acct9", "codiStatus": "ACTIVE", "clabe": CLABE }), WH, util::now()).await;
    assert_eq!(t.get("/merchants/me", &u).await["recipientStatus"], "ACTIVE");
    let (row,): (String,) = sqlx::query_as("SELECT merchants::text FROM merchants").fetch_one(&t.app.db).await.unwrap();
    assert!(!row.contains(CLABE));
}

#[tokio::test]
async fn trial_caps_charges_and_closes_registration() {
    // User 1's id is derived from its key, so it is known before it signs in.
    let operator = auth::account_id(SigningKey::from_bytes(&[1; 32]).verifying_key().as_bytes());
    let t = start_cfg(true, None, |c| { c.trial_limit_centavos = Some(1); c.operator_accounts = vec![operator]; c.operator_recipient = Some("test_acct".into()); }).await;
    let (_, c) = t.call(Method::GET, "/config", "", Value::Null).await;
    assert_eq!(c["trialLimitCentavos"], 1);
    let other = t.user(2).await;
    let (s, e) = t.call(Method::POST, "/merchants", &other.token, json!({ "name": "Otra tienda", "clabe": CLABE, "acceptsTerms": true })).await;
    assert_eq!((s.as_u16(), e["error"]["code"].as_str()), (403, Some("registration_closed")), "{e}");
    let u = t.user(1).await;
    // Even the operator cannot point charges at another bank account.
    assert_eq!(t.call(Method::POST, "/merchants", &u.token, json!({ "name": "koy.", "clabe": CLABE, "acceptsTerms": true })).await.0, 403);
    t.post("/merchants", &u, json!({ "name": "koy.", "clabe": null, "acceptsTerms": true })).await;
    assert_eq!(t.call(Method::POST, "/payments", &u.token, json!({ "amountCentavos": 2, "concept": "Venta" })).await.0, 400);
    Mock::given(method("POST")).and(path("/codi/qr")).and(body_partial_json(json!({ "bankAccountId": "test_acct" }))).respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": "qr1", "qrString": "QR" }))).mount(&t.pey).await;
    let p = t.charge(&u, 1).await;
    assert_eq!(p["status"], "PENDING");
    assert_eq!(t.webhook(&paid("qr1", "tx1", json!(0.01), json!("test_acct")), WH, util::now()).await, 204);
    assert_eq!(t.status(&u, &p).await["status"], "PAID");
}

#[tokio::test]
async fn demo_endpoints_do_not_exist_in_live_mode() {
    let t = start(true).await;
    let u = t.live_merchant().await;
    t.qr("qr1").await;
    let p = t.charge(&u, 100).await;
    assert_eq!(t.demo_pay(&p, json!({})).await, 404);
    let (_, c) = t.call(Method::GET, "/config", "", Value::Null).await;
    assert_eq!(c["paymentMode"], "live");
}

#[tokio::test]
async fn auth_rejects_replay_and_bad_signatures() {
    let t = start(false).await;
    let key = SigningKey::from_bytes(&[3; 32]);
    let (ak, enc) = (util::hex(key.verifying_key().as_bytes()), util::hex(&[3; 32]));
    let (_, c) = t.call(Method::POST, "/auth/challenge", "", json!({ "authKey": ak })).await;
    let sign = |m: &str| util::hex(&key.sign(m.as_bytes()).to_bytes());
    let good = json!({ "challenge": c["challenge"], "signature": sign(c["message"].as_str().unwrap()), "encKey": enc, "encKeySignature": sign(&auth::enc_key_message(&enc)) });
    assert_eq!(t.call(Method::POST, "/auth/verify", "", good.clone()).await.0, 200);
    assert_eq!(t.call(Method::POST, "/auth/verify", "", good).await.0, 401);
    let (_, c) = t.call(Method::POST, "/auth/challenge", "", json!({ "authKey": ak })).await;
    let bad = json!({ "challenge": c["challenge"], "signature": sign("otra cosa"), "encKey": enc, "encKeySignature": sign(&auth::enc_key_message(&enc)) });
    let (s, e) = t.call(Method::POST, "/auth/verify", "", bad).await;
    assert_eq!(s, 401);
    assert!(e["error"]["requestId"].as_str().unwrap().starts_with("req_"));
    assert_eq!(t.call(Method::GET, "/payments", "koyss_nope", Value::Null).await.0, 401);
}

#[tokio::test]
async fn one_bank_account_activates_one_koy_account() {
    let t = start(false).await;
    let (a, b) = (t.user(1).await, t.user(2).await);
    for u in [&a, &b] {
        let p = t.post("/identity/enroll", u, Value::Null).await;
        assert_eq!(t.demo_pay(&p, json!({ "payer": "same-bank-account" })).await, 204);
    }
    let has = |v: Value| v["assurances"].as_array().unwrap().iter().any(|x| x == "PAYMENT_ACTIVATED");
    assert!(has(t.get("/identity/status", &a).await));
    assert!(!has(t.get("/identity/status", &b).await));
    let (row,): (String,) = sqlx::query_as("SELECT nullifier FROM enrollment_nullifiers").fetch_one(&t.app.db).await.unwrap();
    assert!(!row.contains("same-bank"));
}

#[tokio::test]
async fn developer_keys_are_scoped_revocable_and_isolated() {
    let t = start(false).await;
    let (a, b) = (t.user(1).await, t.user(2).await);
    t.merchant(&a).await;
    let k = t.post("/developers/keys", &a, json!({ "name": "POS", "scopes": ["payments:read"] })).await;
    let key = k["apiKey"].as_str().unwrap();
    let new = json!({ "amountCentavos": 100, "concept": "x" });
    assert_eq!(t.call(Method::POST, "/payments", key, new.clone()).await.0, 403);
    assert_eq!(t.call(Method::GET, "/payments", key, Value::Null).await.0, 200);
    assert_eq!(t.call(Method::POST, "/developers/keys", key, json!({ "name": "x", "scopes": ["payments:write"] })).await.0, 403);
    let p = t.charge(&a, 100).await;
    let path = format!("/payments/{}", p["id"].as_str().unwrap());
    assert_eq!(t.call(Method::GET, &path, &b.token, Value::Null).await.0, 404);
    let del = format!("/developers/keys/{}", k["id"].as_str().unwrap());
    assert_eq!(t.call(Method::DELETE, &del, &b.token, Value::Null).await.0, 404);
    assert_eq!(t.call(Method::DELETE, &del, &a.token, Value::Null).await.0, 204);
    assert_eq!(t.call(Method::GET, "/payments", key, Value::Null).await.0, 401);
}

async fn service(t: &T, seller: &User, price: i64) -> Value {
    t.post("/listings", seller, json!({ "kind": "SERVICES", "title": "Mecánico de bicis", "description": "Ajuste y reparación a domicilio", "category": "bicicletas", "priceCentavos": 20000, "area": "Narvarte", "contactPriceCentavos": price })).await
}
fn envelope() -> Value { json!({ "envelope": { "v": 1, "ephemeralKey": "00".repeat(32), "nonce": "00".repeat(24), "ciphertext": "abcd", "signature": "00".repeat(64) }, "consent": true }) }

#[tokio::test]
async fn hybrid_key_is_signed_published_and_optional() {
    let t = start(false).await;
    let key = SigningKey::from_bytes(&[9; 32]);
    let (ak, enc, hybrid) = (util::hex(key.verifying_key().as_bytes()), "09".repeat(32), "ab".repeat(1216));
    let sign = |m: &str| util::hex(&key.sign(m.as_bytes()).to_bytes());
    let login = async |extra: Value| {
        let (_, c) = t.call(Method::POST, "/auth/challenge", "", json!({ "authKey": ak })).await;
        let mut b = json!({ "challenge": c["challenge"], "signature": sign(c["message"].as_str().unwrap()), "encKey": enc, "encKeySignature": sign(&auth::enc_key_message(&enc)) });
        b.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        t.call(Method::POST, "/auth/verify", "", b).await
    };
    let sig = sign(&auth::hybrid_key_message(&enc, &hybrid));
    assert_eq!(login(json!({ "hybridKey": hybrid })).await.0, 401); // unsigned
    assert_eq!(login(json!({ "hybridKeySignature": sig })).await.0, 401);
    assert_eq!(login(json!({ "hybridKey": "ac".repeat(1216), "hybridKeySignature": sig })).await.0, 401); // another key
    assert_eq!(login(json!({ "hybridKey": "ab".repeat(1215), "hybridKeySignature": sign(&auth::hybrid_key_message(&enc, &"ab".repeat(1215))) })).await.0, 401);
    let (s, v) = login(json!({ "hybridKey": hybrid, "hybridKeySignature": sig })).await;
    assert_eq!(s, 200, "{v}");
    let buyer = User { id: v["accountId"].as_str().unwrap().into(), token: v["token"].as_str().unwrap().into() };

    let seller = t.user(1).await;
    for u in [&buyer, &seller] { sqlx::query("UPDATE accounts SET activated_at=1 WHERE id=$1").bind(&u.id).execute(&t.app.db).await.unwrap(); }
    let l = service(&t, &seller, 0).await;
    let ask = async || t.post("/reveal/requests", &buyer, json!({ "listingId": l["id"], "scope": "PHONE" })).await["request"].clone();
    let r = ask().await;
    assert_eq!((r["buyerHybridKey"].as_str(), r["buyerHybridKeySig"].as_str()), (Some(hybrid.as_str()), Some(sig.as_str())));

    // Each version has its own length; unknown versions are refused.
    let path = format!("/reveal/requests/{}/authorize", r["id"].as_str().unwrap());
    let sealed = |v: u8, bytes: usize| { let mut e = envelope(); e["envelope"]["v"] = json!(v); e["envelope"]["ephemeralKey"] = json!("00".repeat(bytes)); e };
    for (v, n) in [(1, 1120), (2, 32), (3, 1120)] { assert_eq!(t.call(Method::POST, &path, &seller.token, sealed(v, n)).await.0, 400, "v{v} {n}"); }
    assert_eq!(t.post(&path, &seller, sealed(2, 1120)).await["envelope"]["v"], 2);

    // An app that predates the key signs in again: the key it cannot use stops being offered.
    assert_eq!(login(json!({})).await.0, 200);
    assert_eq!(ask().await["buyerHybridKey"], Value::Null);
}

#[tokio::test]
async fn pay_to_reveal_full_flow() {
    let t = start(false).await;
    let (seller, buyer, stranger) = (t.activated(1).await, t.activated(2).await, t.activated(3).await);
    t.merchant(&seller).await;
    let l = service(&t, &seller, 1000).await;
    let r = t.post("/reveal/requests", &buyer, json!({ "listingId": l["id"], "scope": "PHONE" })).await;
    let id = r["request"]["id"].as_str().unwrap().to_owned();
    let auth = format!("/reveal/requests/{id}/authorize");
    assert_eq!(r["request"]["status"], "PAYMENT_PENDING");
    assert_eq!(t.call(Method::POST, &auth, &seller.token, envelope()).await.0, 409); // not paid yet
    assert_eq!(t.demo_pay(&r["payment"], json!({})).await, 204);
    assert_eq!(t.call(Method::GET, &format!("/reveal/requests/{id}"), &stranger.token, Value::Null).await.0, 404);
    assert_eq!(t.call(Method::POST, &auth, &buyer.token, envelope()).await.0, 409); // only the seller
    let mut no = envelope();
    no["consent"] = json!(false);
    assert_eq!(t.call(Method::POST, &auth, &seller.token, no).await.0, 400);
    assert_eq!(t.post(&auth, &seller, envelope()).await["status"], "DATA_DELIVERED");
    assert_eq!(t.post(&format!("/reveal/requests/{id}/action"), &buyer, json!({ "action": "resolve" })).await["status"], "RESOLVED");
    let review = json!({ "eventId": id, "rating": 5, "comment": "Muy amable" });
    assert_eq!(t.call(Method::POST, "/reputation/reviews", &stranger.token, review.clone()).await.0, 409);
    assert_eq!(t.call(Method::POST, "/reputation/reviews", &buyer.token, review.clone()).await.0, 204);
    assert_eq!(t.call(Method::POST, "/reputation/reviews", &buyer.token, review).await.0, 409);
    let rep = t.get(&format!("/reputation/{}", seller.id), &buyer).await;
    assert_eq!((rep["counts"]["CONTACT_REVEALED"].as_i64(), rep["counts"]["SERVICE_COMPLETED"].as_i64(), rep["reviews"].as_i64()), (Some(1), None, Some(1)));
}

#[tokio::test]
async fn silence_after_payment_becomes_a_negative_fact_and_refunds_need_the_buyer() {
    let t = start(false).await;
    let (seller, buyer) = (t.activated(1).await, t.activated(2).await);
    t.merchant(&seller).await;
    let l = service(&t, &seller, 1000).await;
    let r = t.post("/reveal/requests", &buyer, json!({ "listingId": l["id"], "scope": "PHONE" })).await;
    t.demo_pay(&r["payment"], json!({})).await;
    let act = format!("/reveal/requests/{}/action", r["request"]["id"].as_str().unwrap());
    sqlx::query("UPDATE reveals SET deadline_at=0").execute(&t.app.db).await.unwrap();
    for _ in 0..2 { reveal::mark_missed(&t.app).await.unwrap(); }
    let rep = t.get(&format!("/reputation/{}", seller.id), &buyer).await;
    assert_eq!(rep["counts"]["UNRESOLVED_REQUEST"], 1);
    assert_eq!(t.post(&act, &buyer, json!({ "action": "dispute" })).await["status"], "DISPUTED");
    assert_eq!(t.post(&act, &seller, json!({ "action": "report_refund" })).await["status"], "REFUND_REQUESTED");
    assert_eq!(t.call(Method::POST, &act, &seller.token, json!({ "action": "confirm_refund" })).await.0, 409);
    assert_eq!(t.post(&act, &buyer, json!({ "action": "confirm_refund" })).await["status"], "REFUND_VERIFIED");
}

#[tokio::test]
async fn offers_need_both_sides_and_market_needs_activation() {
    let t = start(false).await;
    let (seller, buyer, guest) = (t.activated(1).await, t.activated(2).await, t.user(3).await);
    let goods = json!({ "kind": "GOODS", "title": "Bicicleta", "description": "Rodada 26, buen estado", "category": "bicicletas", "condition": "GOOD", "priceCentavos": 150000, "area": "Narvarte" });
    let (s, e) = t.call(Method::POST, "/listings", &guest.token, goods.clone()).await;
    assert_eq!((s, e["error"]["code"].as_str()), (StatusCode::FORBIDDEN, Some("enrollment_required")));
    let l = t.post("/listings", &seller, goods).await;
    let offers = format!("/listings/{}/offers", l["id"].as_str().unwrap());
    assert_eq!(t.call(Method::POST, &offers, &seller.token, json!({ "amountCentavos": 1 })).await.0, 400);
    let o = t.post(&offers, &buyer, json!({ "amountCentavos": 140000, "message": "¿Aceptas?" })).await;
    let act = format!("/offers/{}/action", o["id"].as_str().unwrap());
    assert_eq!(t.call(Method::POST, &act, &buyer.token, json!({ "action": "accept" })).await.0, 409);
    t.post(&act, &seller, json!({ "action": "accept" })).await;
    for _ in 0..2 { assert_eq!(t.post(&act, &seller, json!({ "action": "complete" })).await["status"], "ACCEPTED"); }
    assert_eq!(t.post(&act, &buyer, json!({ "action": "complete" })).await["status"], "COMPLETED");
    let rep = t.get(&format!("/reputation/{}", seller.id), &buyer).await;
    assert_eq!(rep["counts"], json!({ "GOODS_COMPLETED": 1 }));
    let found = t.get("/listings?q=bici&kind=GOODS", &buyer).await;
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(t.get("/listings?q=%25%25", &buyer).await.as_array().unwrap().len(), 0); // wildcards are literals
}

#[tokio::test]
async fn one_membership_per_activated_account_and_endorsements_are_bound_to_a_place() {
    let key = koy_sign::Key::from_seeds(&[3; 48]).secret_hex();
    let address = |b: u8| format!("0x{}", util::hex(&[b; 20]));
    assert!(koy_api::attest::Attester::new(&util::hex(&[3; 32]), &address(1), None, 84532).is_err()); // an ECDSA key
    let attester = koy_api::attest::Attester::new(&key, &address(1), Some(&address(2)), 84532).unwrap();
    let t = start_with(false, Some(attester)).await;
    let (member, other, guest) = (t.activated(1).await, t.activated(3).await, t.user(2).await);
    let words = [words::commitment(&[1; 64]), words::commitment(&[2; 64])];
    let dec = |w: &[u8; 32]| U256::from_be_bytes(*w).to_string();
    let (mine, theirs) = (json!({ "commitment": dec(&words[0]) }), json!({ "commitment": dec(&words[1]) }));
    assert_eq!(t.call(Method::POST, "/membership", &guest.token, mine.clone()).await.0, 403);
    // The contract cannot insert a commitment outside the field: better to say so now.
    for bad in ["0", "x", "", &U256::MAX.to_string()] { assert_eq!(t.call(Method::POST, "/membership", &member.token, json!({ "commitment": bad })).await.0, 400); }
    for _ in 0..2 { assert_eq!(t.call(Method::POST, "/membership", &member.token, mine.clone()).await.0, 204); }
    assert_eq!(t.call(Method::POST, "/membership", &member.token, theirs.clone()).await.0, 409);
    // Not listed until the relayer reports it onchain.
    assert_eq!(t.get("/membership", &guest).await["members"], json!([]));
    assert_eq!(t.call(Method::POST, "/membership", &other.token, theirs).await.0, 204);
    sqlx::query("UPDATE members SET relay_status='CONFIRMED', block=CASE WHEN account_id=$1 THEN 1 ELSE 2 END").bind(&member.id).execute(&t.app.db).await.unwrap();
    assert_eq!(t.get("/membership", &guest).await["members"], json!([dec(&words[0]), dec(&words[1])]));

    let points = t.get("/meet/points", &guest).await;
    let place = |i: usize| points[i]["id"].as_str().unwrap().to_owned();
    let scope = |id: &str| words::scope(&keccak256((U256::from(84532), alloy::primitives::Address::repeat_byte(2), keccak256(format!("meet:{id}"))).abi_encode()).0);
    let send = |id: String, body: Value| { let t = &t; async move { t.call(Method::POST, &format!("/meet/points/{id}/endorse"), "", body).await.0 } };
    let body = |(root, nf, proof): &([u8; 32], [u8; 32], Vec<u8>)| json!({ "root": dec(root), "nullifier": dec(nf), "proof": base64::engine::general_purpose::STANDARD.encode(proof) });
    // Made before the second member joined: the contract still takes that root.
    let good = words::prove(&[1; 64], &words[..1], &scope(&place(0))).unwrap();
    assert_eq!(send("nope".into(), body(&good)).await, 404);
    assert_eq!(send(place(1), body(&good)).await, 400);
    let mut altered = good.clone();
    altered.2[50_000] ^= 1;
    assert_eq!(send(place(0), body(&altered)).await, 400);
    // A sound proof over a group of one's own.
    let own = words::prove(&[9; 64], &[words::commitment(&[9; 64])], &scope(&place(0))).unwrap();
    assert_eq!(send(place(0), body(&own)).await, 400);
    assert_eq!(send(place(0), json!({ "root": "1", "nullifier": "2", "proof": "" })).await, 400);
    let queued = || async { sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM endorsements").fetch_one(&t.app.db).await.unwrap() };
    assert_eq!(queued().await, 0);
    assert_eq!(send(place(0), body(&good)).await, 202);
    // Another proof by the same member for the same place.
    let again = words::prove(&[1; 64], &words, &scope(&place(0))).unwrap();
    assert!(again.2 != good.2 && again.1 == good.1);
    assert_eq!(send(place(0), body(&again)).await, 409);
    assert_eq!(send(place(1), body(&words::prove(&[1; 64], &words, &scope(&place(1))).unwrap())).await, 202);
    assert_eq!(queued().await, 2);
    // Without contracts the feature says so instead of pretending.
    assert_eq!(start(false).await.call(Method::GET, "/membership", "", Value::Null).await.0, 503);
}
