use crate::{auth::{Caller, Session}, error::*, merchants, provider::*, reveal, util, App};
use axum::{body::Bytes, extract::{Path, State}, http::{HeaderMap, StatusCode}, Json};
use koy_core::payment::{judge, Expected, PaymentStatus, Settlement, Verdict};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;

#[derive(sqlx::FromRow, Serialize, ToSchema, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub id: String,
    /// SALE, REVEAL or ENROLLMENT
    pub purpose: String,
    pub amount_centavos: i64,
    pub concept: String,
    pub reference: Option<String>,
    /// "live" or "demo". A demo payment never moves money.
    pub mode: String,
    /// CREATED, PENDING, PAID, EXPIRED, FAILED or RECONCILIATION_REQUIRED
    pub status: String,
    pub reason: Option<String>,
    /// Settled after the QR expired
    pub late: bool,
    /// Additional transfers received for the same QR; the merchant owes a refund
    pub extra_payments: i32,
    /// Encode this text as a QR image
    pub qr_string: Option<String>,
    /// Opens the public payment page for this charge only
    pub checkout_token: String,
    pub paid_at: Option<i64>,
    pub expires_at: i64,
    pub created_at: i64,
    #[serde(skip)] pub account_id: String,
    #[serde(skip)] pub num_ref: String,
    #[serde(skip)] pub provider_charge_id: Option<String>,
    #[serde(skip)] pub recipient_id: Option<String>,
    #[serde(skip)] pub checks: i32,
}

pub struct Draft<'a> {
    pub account: &'a str,
    pub merchant: Option<&'a merchants::Merchant>,
    pub purpose: &'static str,
    pub amount: i64,
    pub concept: &'a str,
    pub reference: Option<&'a str>,
    pub expires_in: i64,
    pub idempotency_key: &'a str,
}
/// Banxico caps CoDi transfers at 8,000 MXN.
pub const MAX_CODI: i64 = 800_000;

/// Writes the intent before any network call. Returns false if the key was used.
pub async fn insert(db: &mut PgConnection, app: &App, d: &Draft<'_>) -> ApiResult<(Payment, bool)> {
    if !(1..=MAX_CODI).contains(&d.amount) { return Err(ApiError::bad("CoDi acepta montos de $0.01 a $8,000.00")); }
    if let Some(max) = app.cfg.trial_limit_centavos.filter(|max| d.amount > *max) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "trial_limit", format!("Esta es una prueba con dinero real: cada cobro CoDi es de ${} como máximo", koy_core::money::centavos_to_pesos(max))));
    }
    if !(360..=86400).contains(&d.expires_in) { return Err(ApiError::bad("La vigencia debe ser de 6 minutos a 24 horas")); }
    if d.idempotency_key.is_empty() || d.idempotency_key.len() > 100 { return Err(ApiError::bad("Falta Idempotency-Key")); }
    let recipient = match d.merchant { Some(m) if !m.uses_operator_account => m.recipient_id.clone(), _ => app.cfg.operator_recipient.clone() };
    let num_ref = rand::rng().random_range(1..=9_999_999u32).to_string();
    let now = util::now();
    let new: Option<Payment> = sqlx::query_as(
        "INSERT INTO payments (id,account_id,merchant_id,purpose,amount_centavos,concept,reference,num_ref,mode,recipient_id,status,checkout_token,idempotency_key,expires_at,created_at,next_check_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'CREATED',$11,$12,$13,$14,$14+120) ON CONFLICT (account_id,idempotency_key) DO NOTHING RETURNING *",
    ).bind(util::id("pay")).bind(d.account).bind(d.merchant.map(|m| &m.id)).bind(d.purpose).bind(d.amount)
    .bind(d.concept).bind(d.reference).bind(num_ref).bind(app.cfg.provider.mode()).bind(recipient)
    .bind(util::secret("chk")).bind(d.idempotency_key).bind(now + d.expires_in).bind(now)
    .fetch_optional(&mut *db).await?;
    if let Some(p) = new { return Ok((p, true)); }
    let old: Payment = sqlx::query_as("SELECT * FROM payments WHERE account_id=$1 AND idempotency_key=$2").bind(d.account).bind(d.idempotency_key).fetch_one(db).await?;
    if old.amount_centavos != d.amount || old.purpose != d.purpose || old.reference.as_deref() != d.reference {
        return Err(ApiError::new(StatusCode::CONFLICT, "idempotency_mismatch", "Esa Idempotency-Key ya se usó con otros datos"));
    }
    Ok((old, false))
}

/// Asks the provider for the QR. Pey has no idempotency key, so a timeout is never
/// retried on the same payment: the caller never saw that QR, hence nobody can pay
/// it, and the attempt is closed as FAILED. If money arrived anyway, the payment id
/// in the charge metadata still links it here.
pub async fn issue(app: &App, p: Payment) -> ApiResult<Payment> {
    let res = app.cfg.provider.create_charge(ChargeRequest {
        payment_id: &p.id, amount_centavos: p.amount_centavos, concept: &p.concept, num_ref: &p.num_ref,
        expires_in: (p.expires_at - util::now()).max(360), recipient: p.recipient_id.as_deref(),
    }).await;
    let q = match res {
        Ok(c) => sqlx::query_as("UPDATE payments SET status=CASE WHEN status='CREATED' THEN 'PENDING' ELSE status END, provider_charge_id=$2, qr_string=$3, next_check_at=$4 WHERE id=$1 RETURNING *")
            .bind(&p.id).bind(c.id).bind(c.qr_string).bind(util::now() + 10),
        Err(e) => {
            tracing::warn!(payment = p.id, ?e, "charge not created");
            let reason = match e { ProviderError::Rejected(m) => format!("provider_rejected: {m}"), ProviderError::Unknown(_) => "provider_unreachable".into() };
            sqlx::query_as("UPDATE payments SET status=CASE WHEN status='CREATED' THEN 'FAILED' ELSE status END, reason=COALESCE(reason,$2), provider_charge_id=$3, next_check_at=NULL WHERE id=$1 RETURNING *")
                .bind(&p.id).bind(reason).bind(None::<String>)
        }
    };
    Ok(q.fetch_one(&app.db).await?)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome { Paid, Duplicate, Extra, Mismatch, Unmatched }

/// The only way a payment becomes PAID. Exactly-once per provider transaction.
pub async fn settle(app: &App, s: &Settled, source: &str) -> ApiResult<Outcome> {
    let mode = app.cfg.provider.mode();
    let mut tx = app.db.begin().await?;
    let p: Option<Payment> = sqlx::query_as("SELECT * FROM payments WHERE mode=$1 AND (provider_charge_id=$2 OR id=$3) ORDER BY (provider_charge_id=$2) DESC NULLS LAST LIMIT 1 FOR UPDATE")
        .bind(mode).bind(&s.charge_id).bind(&s.payment_hint).fetch_optional(&mut *tx).await?;
    let verdict = p.as_ref().map(|p| judge(
        &Expected { status: PaymentStatus::parse(&p.status).unwrap_or(PaymentStatus::ReconciliationRequired), amount_centavos: p.amount_centavos, recipient: p.recipient_id.as_deref(), expires_at: p.expires_at },
        &Settlement { amount_centavos: s.amount_centavos, currency: &s.currency, recipient: s.recipient.as_ref().map(|r| r.as_deref()), paid_at: s.paid_at },
    ));
    let (kind, detail, outcome) = match verdict {
        None => ("UNMATCHED", None, Outcome::Unmatched),
        Some(Verdict::Accept { .. }) => ("PAID", None, Outcome::Paid),
        Some(Verdict::Mismatch(f)) => ("MISMATCH", Some(f), Outcome::Mismatch),
        Some(Verdict::ExtraPayment) => ("EXTRA_PAYMENT", None, Outcome::Extra),
    };
    let fresh = sqlx::query("INSERT INTO payment_events (payment_id,mode,kind,source,transaction_id,amount_centavos,detail,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (mode,transaction_id) DO NOTHING")
        .bind(p.as_ref().map(|p| &p.id)).bind(mode).bind(kind).bind(source).bind(&s.transaction_id).bind(s.amount_centavos).bind(detail).bind(util::now())
        .execute(&mut *tx).await?.rows_affected() == 1;
    if !fresh { return Ok(Outcome::Duplicate); }
    if let (Some(p), Some(v)) = (p, verdict) {
        match v {
            Verdict::Accept { late } => {
                sqlx::query("UPDATE payments SET status='PAID', reason=NULL, late=$2, transaction_id=$3, paid_at=$4, next_check_at=NULL WHERE id=$1")
                    .bind(&p.id).bind(late).bind(&s.transaction_id).bind(s.paid_at).execute(&mut *tx).await?;
                match p.purpose.as_str() {
                    "ENROLLMENT" => activate(&mut tx, app, &p, s).await?,
                    "REVEAL" => reveal::on_paid(&mut tx, &p.id).await?,
                    _ => {}
                }
            }
            Verdict::Mismatch(f) => { sqlx::query("UPDATE payments SET status='RECONCILIATION_REQUIRED', reason=$2 WHERE id=$1").bind(&p.id).bind(format!("{f}_mismatch")).execute(&mut *tx).await?; }
            Verdict::ExtraPayment => { sqlx::query("UPDATE payments SET extra_payments=extra_payments+1 WHERE id=$1").bind(&p.id).execute(&mut *tx).await?; }
        }
    }
    tx.commit().await?;
    if outcome != Outcome::Paid { tracing::warn!(?outcome, source, "settlement needs attention"); }
    Ok(outcome)
}

/// One bank account activates one KOY account. This limits cheap multi-accounting;
/// it does not prove who the person is.
async fn activate(tx: &mut PgConnection, app: &App, p: &Payment, s: &Settled) -> ApiResult<()> {
    let reason = match &s.payer_clabe {
        None => Some("payer_account_missing"),
        Some(clabe) => {
            let nullifier = app.cfg.commitment("enrollment", clabe);
            sqlx::query("INSERT INTO enrollment_nullifiers VALUES ($1,$2) ON CONFLICT DO NOTHING").bind(&nullifier).bind(&p.account_id).execute(&mut *tx).await?;
            let (owner,): (String,) = sqlx::query_as("SELECT account_id FROM enrollment_nullifiers WHERE nullifier=$1").bind(&nullifier).fetch_one(&mut *tx).await?;
            (owner != p.account_id).then_some("bank_account_already_enrolled")
        }
    };
    match reason {
        Some(r) => sqlx::query("UPDATE payments SET reason=$2 WHERE id=$1").bind(&p.id).bind(r).execute(tx).await?,
        None => sqlx::query("UPDATE accounts SET activated_at=COALESCE(activated_at,$2) WHERE id=$1").bind(&p.account_id).bind(util::now()).execute(tx).await?,
    };
    Ok(())
}

/// Polls due charges so a lost webhook never loses a payment, and expires old ones.
pub async fn reconcile_due(app: &App) -> ApiResult<()> {
    let due: Vec<Payment> = sqlx::query_as("SELECT * FROM payments WHERE next_check_at<=$1 AND mode=$2 ORDER BY next_check_at LIMIT 20").bind(util::now()).bind(app.cfg.provider.mode()).fetch_all(&app.db).await?;
    for p in due { if let Err(e) = reconcile(app, &p).await { tracing::warn!(payment = p.id, ?e, "reconcile"); } }
    Ok(())
}
pub async fn reconcile(app: &App, p: &Payment) -> ApiResult<()> {
    let Some(charge) = &p.provider_charge_id else {
        // The process died between saving the intent and getting the QR.
        sqlx::query("UPDATE payments SET status='FAILED', reason='interrupted', next_check_at=NULL WHERE id=$1 AND status='CREATED'").bind(&p.id).execute(&app.db).await?;
        return Ok(());
    };
    let found = app.cfg.provider.settlements(charge).await;
    let reachable = found.is_ok();
    for s in found.unwrap_or_default() { settle(app, &s, "reconciliation").await?; }
    let now = util::now();
    // Only expire after the provider confirmed there is no settlement.
    let expired = reachable && now > p.expires_at + 30;
    // Someone is usually waiting at the counter for the first two minutes.
    let next = if now <= p.expires_at { now + if p.checks < 12 { 10 } else { 15 << (p.checks - 12).min(4) } } else { now + (300i64 << p.checks.min(8)) };
    let next = (next < p.expires_at + 3 * 86400).then_some(next);
    sqlx::query("UPDATE payments SET checks=checks+1, next_check_at=$2, status=CASE WHEN status='PENDING' AND $3 THEN 'EXPIRED' ELSE status END WHERE id=$1 AND status IN ('PENDING','EXPIRED','RECONCILIATION_REQUIRED')")
        .bind(&p.id).bind(next).bind(expired).execute(&app.db).await?;
    if expired { reveal::on_expired(&app.db, &p.id).await?; }
    Ok(())
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewPayment {
    pub amount_centavos: i64,
    /// Shown to the payer, up to 40 characters
    pub concept: String,
    /// Your own order id
    pub reference: Option<String>,
    /// Seconds, 360 to 86400. Default 900.
    pub expires_in: Option<i64>,
}

#[utoipa::path(post, path = "/payments", tag = "payments", security(("bearer" = [])), params(("Idempotency-Key" = String, Header, description = "Unique per charge; safe to retry")), request_body = NewPayment,
    responses((status = 200, body = Payment), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn create(State(app): State<App>, caller: Caller, headers: HeaderMap, Json(r): Json<NewPayment>) -> ApiResult<Json<Payment>> {
    let account = caller.require("payments:write")?;
    let concept = crate::text(&r.concept, 1, 40, "concepto")?;
    let reference = r.reference.as_deref().map(|x| crate::text(x, 1, 100, "referencia")).transpose()?;
    let merchant = merchants::receiving(&app, account).await?;
    let key = headers.get("idempotency-key").and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut db = app.db.acquire().await?;
    let (p, new) = insert(&mut db, &app, &Draft { account, merchant: Some(&merchant), purpose: "SALE", amount: r.amount_centavos, concept: &concept, reference: reference.as_deref(), expires_in: r.expires_in.unwrap_or(900), idempotency_key: key }).await?;
    drop(db);
    Ok(Json(if new { issue(&app, p).await? } else { p }))
}

async fn owned(app: &App, id: &str, account: &str) -> ApiResult<Payment> {
    // The receiving merchant may also read charges that buyers opened.
    sqlx::query_as("SELECT p.* FROM payments p LEFT JOIN merchants m ON m.id=p.merchant_id WHERE p.id=$1 AND (p.account_id=$2 OR m.account_id=$2)")
        .bind(id).bind(account).fetch_optional(&app.db).await?.ok_or_else(ApiError::not_found)
}
#[utoipa::path(get, path = "/payments/{id}", tag = "payments", security(("bearer" = [])), params(("id" = String, Path)), responses((status = 200, body = Payment), (status = 404, body = ErrorBody)))]
pub async fn get(State(app): State<App>, caller: Caller, Path(id): Path<String>) -> ApiResult<Json<Payment>> {
    Ok(Json(owned(&app, &id, caller.require("payments:read")?).await?))
}
#[utoipa::path(get, path = "/payments", tag = "payments", security(("bearer" = [])), responses((status = 200, body = Vec<Payment>)))]
pub async fn list(State(app): State<App>, caller: Caller) -> ApiResult<Json<Vec<Payment>>> {
    let account = caller.require("payments:read")?;
    Ok(Json(sqlx::query_as("SELECT * FROM payments WHERE account_id=$1 ORDER BY created_at DESC LIMIT 100").bind(account).fetch_all(&app.db).await?))
}

#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaymentEvent { pub kind: String, pub source: String, pub amount_centavos: Option<i64>, pub detail: Option<String>, pub created_at: i64 }
#[utoipa::path(get, path = "/payments/{id}/events", tag = "payments", security(("bearer" = [])), params(("id" = String, Path)), responses((status = 200, body = Vec<PaymentEvent>), (status = 404, body = ErrorBody)))]
pub async fn events(State(app): State<App>, caller: Caller, Path(id): Path<String>) -> ApiResult<Json<Vec<PaymentEvent>>> {
    let p = owned(&app, &id, caller.require("payments:read")?).await?;
    Ok(Json(sqlx::query_as("SELECT kind,source,amount_centavos,detail,created_at FROM payment_events WHERE payment_id=$1 ORDER BY id").bind(p.id).fetch_all(&app.db).await?))
}

#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Checkout { pub amount_centavos: i64, pub concept: String, pub merchant_name: Option<String>, pub mode: String, pub status: String, pub qr_string: Option<String>, pub expires_at: i64 }
/// Public view of one charge for a guest payer. The token is the capability.
#[utoipa::path(get, path = "/checkout/{token}", tag = "payments", params(("token" = String, Path)), responses((status = 200, body = Checkout), (status = 404, body = ErrorBody)))]
pub async fn checkout(State(app): State<App>, Path(token): Path<String>) -> ApiResult<Json<Checkout>> {
    sqlx::query_as("SELECT p.amount_centavos,p.concept,m.name AS merchant_name,p.mode,p.status,p.qr_string,p.expires_at FROM payments p LEFT JOIN merchants m ON m.id=p.merchant_id WHERE p.checkout_token=$1 AND p.expires_at>$2-86400")
        .bind(token).bind(util::now()).fetch_optional(&app.db).await?.map(Json).ok_or_else(ApiError::not_found)
}

#[utoipa::path(post, path = "/identity/enroll", tag = "identity", security(("bearer" = [])), responses((status = 200, body = Payment), (status = 409, body = ErrorBody)))]
pub async fn enroll(State(app): State<App>, Session(account): Session, headers: HeaderMap) -> ApiResult<Json<Payment>> {
    if crate::auth::require_activated(&app, &account).await.is_ok() { return Err(ApiError::conflict("Tu cuenta ya está activa")); }
    let key = headers.get("idempotency-key").and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut db = app.db.acquire().await?;
    let (p, new) = insert(&mut db, &app, &Draft { account: &account, merchant: None, purpose: "ENROLLMENT", amount: app.cfg.enrollment_centavos, concept: "Inscripcion KOY", reference: None, expires_in: 900, idempotency_key: key }).await?;
    drop(db);
    Ok(Json(if new { issue(&app, p).await? } else { p }))
}

pub async fn handle_webhook(app: &App, headers: &HeaderMap, body: &[u8]) -> ApiResult<()> {
    let event = app.cfg.provider.verify_webhook(body, headers).map_err(|e| {
        tracing::warn!(reason = e, "webhook rejected");
        if e == "signature" { ApiError::new(StatusCode::UNAUTHORIZED, "invalid_signature", "Firma inválida") } else { ApiError::bad("Evento inválido") }
    })?;
    match event {
        Event::Paid(s) => { settle(app, &s, "webhook").await?; }
        Event::RecipientActive(id) => { sqlx::query("UPDATE merchants SET recipient_status='ACTIVE', recipient_error=NULL, next_check_at=NULL WHERE recipient_id=$1").bind(id).execute(&app.db).await?; }
        Event::Ignored => {}
    }
    Ok(())
}
#[utoipa::path(post, path = "/webhooks/pey", tag = "webhooks", request_body = String, responses((status = 204), (status = 401, body = ErrorBody)))]
pub async fn webhook(State(app): State<App>, headers: HeaderMap, body: Bytes) -> ApiResult<StatusCode> {
    // The public route is only for Pey; demo events are injected below.
    if app.cfg.provider.mode() == "demo" { return Err(ApiError::not_found()); }
    handle_webhook(&app, &headers, &body).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DemoPay { /// Overrides the amount to demonstrate reconciliation
    pub amount_centavos: Option<i64>, /// Synthetic 18-digit payer account
    pub payer: Option<String> }
/// DEMO MODE ONLY. Simulates the payer's bank; moves no money. 404 in live mode.
#[utoipa::path(post, path = "/demo/checkout/{token}/pay", tag = "demo", params(("token" = String, Path)), request_body = DemoPay, responses((status = 204), (status = 404, body = ErrorBody)))]
pub async fn demo_pay(State(app): State<App>, Path(token): Path<String>, Json(r): Json<DemoPay>) -> ApiResult<StatusCode> {
    if app.cfg.provider.mode() != "demo" { return Err(ApiError::not_found()); }
    let p: Payment = sqlx::query_as("SELECT * FROM payments WHERE checkout_token=$1 AND mode='demo'").bind(token).fetch_optional(&app.db).await?.ok_or_else(ApiError::not_found)?;
    let pesos = koy_core::money::centavos_to_pesos(r.amount_centavos.unwrap_or(p.amount_centavos).max(0));
    // Each simulated payer defaults to its own synthetic bank account.
    let payer = r.payer.unwrap_or_else(|| p.account_id.clone());
    let body = format!(
        r#"{{"type":"codi.qr.payment_received","amount":{pesos},"bankAccountId":{},"codiQrId":{},"datePaid":{},"transactionId":{},"metadata":{{"clabe":{},"externalMetadata":{{}}}}}}"#,
        serde_json::json!(p.recipient_id), serde_json::json!(p.provider_charge_id), util::now(), serde_json::json!(util::id("demotx")), serde_json::json!(payer),
    );
    let headers = app.cfg.provider.demo_event(&body).ok_or_else(ApiError::not_found)?;
    handle_webhook(&app, &headers, body.as_bytes()).await?;
    Ok(StatusCode::NO_CONTENT)
}
