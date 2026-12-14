//! Pay-to-reveal. Not escrow and not atomic: the buyer pays the seller's bank
//! account directly and the seller then chooses to disclose. What KOY guarantees is
//! that an unanswered paid request becomes a public negative fact.
use crate::{attest, auth::{require_activated, Session}, error::*, market, merchants, payments::{self, Draft, Payment}, util, App};
use axum::{extract::{Path, State}, http::HeaderMap, Json};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

const ANSWER_SECS: i64 = 48 * 3600;

#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Reveal {
    pub id: String, pub listing_id: String, pub listing_title: String, pub seller_id: String, pub buyer_id: String,
    pub payment_id: Option<String>, pub amount_centavos: i64, /// PHONE or BUSINESS_ADDRESS
    pub scope: String,
    /// REQUESTED, PAYMENT_PENDING, PAYMENT_VERIFIED, DATA_DELIVERED, REFUND_REQUESTED, REFUND_VERIFIED, DISPUTED, RESOLVED, CANCELLED
    pub status: String,
    /// End-to-end encrypted; only the buyer can open it
    #[schema(value_type = Option<Envelope>)]
    pub envelope: Option<sqlx::types::Json<Envelope>>,
    pub deadline_at: Option<i64>, pub missed_deadline: bool, pub created_at: i64,
    /// Keys are self-certifying: accountId is derived from authKey, which signs encKey and hybridKey
    pub buyer_auth_key: String, pub buyer_enc_key: String, pub buyer_enc_key_sig: String,
    /// Missing when the buyer's app predates it
    pub buyer_hybrid_key: Option<String>, pub buyer_hybrid_key_sig: Option<String>, pub seller_auth_key: String,
}
macro_rules! reveal { ($tail:literal) => { concat!("SELECT r.*, l.title AS listing_title, b.auth_key AS buyer_auth_key, b.enc_key AS buyer_enc_key, b.enc_key_sig AS buyer_enc_key_sig, b.hybrid_key AS buyer_hybrid_key, b.hybrid_key_sig AS buyer_hybrid_key_sig, s.auth_key AS seller_auth_key FROM reveals r JOIN listings l ON l.id=r.listing_id JOIN accounts b ON b.id=r.buyer_id JOIN accounts s ON s.id=r.seller_id ", $tail) } }

#[derive(Serialize, Deserialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope { /// 1: X25519. 2: X-Wing (ML-KEM-768 + X25519)
    pub v: u8, /// v1: ephemeral X25519 key, 32 bytes. v2: X-Wing encapsulation, 1120 bytes
    pub ephemeral_key: String, pub nonce: String, pub ciphertext: String, pub signature: String }

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewReveal { pub listing_id: String, pub scope: String }
#[derive(Serialize, ToSchema)]
pub struct RevealStarted { pub request: Reveal, pub payment: Option<Payment> }

async fn load(app: &App, id: &str, account: &str) -> ApiResult<Reveal> {
    sqlx::query_as(reveal!("WHERE r.id=$1 AND $2 IN (r.buyer_id,r.seller_id)")).bind(id).bind(account).fetch_optional(&app.db).await?.ok_or_else(ApiError::not_found)
}

#[utoipa::path(post, path = "/reveal/requests", tag = "reveal", security(("bearer" = [])), params(("Idempotency-Key" = String, Header)), request_body = NewReveal, responses((status = 200, body = RevealStarted), (status = 409, body = ErrorBody)))]
pub async fn create(State(app): State<App>, Session(buyer): Session, headers: HeaderMap, Json(r): Json<NewReveal>) -> ApiResult<Json<RevealStarted>> {
    require_activated(&app, &buyer).await?;
    if !matches!(r.scope.as_str(), "PHONE" | "BUSINESS_ADDRESS") { return Err(ApiError::bad("Dato solicitado inválido")); }
    let l = market::load(&app, &r.listing_id).await?;
    if l.status != "ACTIVE" { return Err(ApiError::conflict("La publicación ya no está activa")); }
    if l.account_id == buyer { return Err(ApiError::bad("Es tu propia publicación")); }
    let id = util::id("rev");
    let now = util::now();
    let insert = |payment: Option<String>, status: &'static str, deadline: Option<i64>| {
        sqlx::query("INSERT INTO reveals (id,listing_id,seller_id,buyer_id,payment_id,amount_centavos,scope,status,deadline_at,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(id.clone()).bind(l.id.clone()).bind(l.account_id.clone()).bind(buyer.clone()).bind(payment).bind(l.contact_price_centavos).bind(r.scope.clone()).bind(status).bind(deadline).bind(now)
    };
    if l.contact_price_centavos == 0 {
        insert(None, "REQUESTED", None).execute(&app.db).await?;
        return Ok(Json(RevealStarted { request: load(&app, &id, &buyer).await?, payment: None }));
    }
    let merchant = merchants::receiving(&app, &l.account_id).await?;
    let key = headers.get("idempotency-key").and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut tx = app.db.begin().await?;
    let reference = format!("{}:{}", l.id, r.scope);
    let (p, new) = payments::insert(&mut tx, &app, &Draft { account: &buyer, merchant: Some(&merchant), purpose: "REVEAL", amount: l.contact_price_centavos, concept: "Contacto KOY", reference: Some(&reference), expires_in: 900, idempotency_key: key }).await?;
    if new { insert(Some(p.id.clone()), "PAYMENT_PENDING", None).execute(&mut *tx).await?; }
    tx.commit().await?;
    let p = if new { payments::issue(&app, p).await? } else { p };
    if p.status == "FAILED" { on_expired(&app.db, &p.id).await?; }
    let request = sqlx::query_as(reveal!("WHERE r.payment_id=$1")).bind(&p.id).fetch_one(&app.db).await?;
    Ok(Json(RevealStarted { request, payment: Some(p) }))
}

/// Called inside the settlement transaction.
pub async fn on_paid(tx: &mut PgConnection, payment_id: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE reveals SET status='PAYMENT_VERIFIED', deadline_at=$2 WHERE payment_id=$1 AND status IN ('PAYMENT_PENDING','CANCELLED')").bind(payment_id).bind(util::now() + ANSWER_SECS).execute(tx).await?;
    Ok(())
}
pub async fn on_expired(db: &PgPool, payment_id: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE reveals SET status='CANCELLED' WHERE payment_id=$1 AND status='PAYMENT_PENDING'").bind(payment_id).execute(db).await?;
    Ok(())
}

#[utoipa::path(get, path = "/reveal/requests", tag = "reveal", security(("bearer" = [])), responses((status = 200, body = Vec<Reveal>)))]
pub async fn list(State(app): State<App>, Session(account): Session) -> ApiResult<Json<Vec<Reveal>>> {
    Ok(Json(sqlx::query_as(reveal!("WHERE (r.buyer_id=$1 OR (r.seller_id=$1 AND r.status NOT IN ('PAYMENT_PENDING','CANCELLED'))) ORDER BY r.created_at DESC LIMIT 100")).bind(account).fetch_all(&app.db).await?))
}
#[utoipa::path(get, path = "/reveal/requests/{id}", tag = "reveal", security(("bearer" = [])), params(("id" = String, Path)), responses((status = 200, body = Reveal), (status = 404, body = ErrorBody)))]
pub async fn get(State(app): State<App>, Session(account): Session, Path(id): Path<String>) -> ApiResult<Json<Reveal>> { load(&app, &id, &account).await.map(Json) }

#[derive(Deserialize, ToSchema)]
pub struct Authorize { pub envelope: Envelope, /// The seller confirms the data is their own
    pub consent: bool }
#[utoipa::path(post, path = "/reveal/requests/{id}/authorize", tag = "reveal", security(("bearer" = [])), params(("id" = String, Path)), request_body = Authorize, responses((status = 200, body = Reveal), (status = 409, body = ErrorBody)))]
pub async fn authorize(State(app): State<App>, Session(seller): Session, Path(id): Path<String>, Json(r): Json<Authorize>) -> ApiResult<Json<Reveal>> {
    if !r.consent { return Err(ApiError::bad("Debes autorizar que se compartan tus datos")); }
    let e = &r.envelope;
    let encapsulated = match e.v {
        1 => util::unhex::<32>(&e.ephemeral_key).is_some(),
        2 => util::unhex::<1120>(&e.ephemeral_key).is_some(),
        _ => false,
    };
    if !encapsulated || util::unhex::<24>(&e.nonce).is_none() || util::unhex::<64>(&e.signature).is_none() || e.ciphertext.len() > 4096 || !e.ciphertext.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::bad("Mensaje cifrado inválido"));
    }
    let mut tx = app.db.begin().await?;
    // A paid request that was disputed for silence can still be answered.
    let n = sqlx::query("UPDATE reveals SET status='DATA_DELIVERED', envelope=$3 WHERE id=$1 AND seller_id=$2 AND (status IN ('REQUESTED','PAYMENT_VERIFIED') OR (status='DISPUTED' AND envelope IS NULL))")
        .bind(&id).bind(&seller).bind(sqlx::types::Json(&r.envelope)).execute(&mut *tx).await?.rows_affected();
    if n == 0 { return Err(ApiError::conflict("La solicitud no está lista para compartir datos")); }
    attest::record(&mut tx, &app.cfg, "CONTACT_REVEALED", &id, &seller).await?;
    tx.commit().await?;
    load(&app, &id, &seller).await.map(Json)
}

#[derive(Deserialize, ToSchema)]
pub struct RevealAction { /// resolve, dispute, confirm_refund (buyer); report_refund (seller)
    pub action: String }
/// A reported refund stays unverified until the buyer confirms the money arrived.
/// KOY has no bank evidence of refunds.
#[utoipa::path(post, path = "/reveal/requests/{id}/action", tag = "reveal", security(("bearer" = [])), params(("id" = String, Path)), request_body = RevealAction, responses((status = 200, body = Reveal), (status = 409, body = ErrorBody)))]
pub async fn act(State(app): State<App>, Session(account): Session, Path(id): Path<String>, Json(r): Json<RevealAction>) -> ApiResult<Json<Reveal>> {
    let mut tx = app.db.begin().await?;
    let q = match r.action.as_str() {
        "resolve" => sqlx::query("UPDATE reveals SET status='RESOLVED' WHERE id=$1 AND buyer_id=$2 AND (status='DATA_DELIVERED' OR (status='DISPUTED' AND envelope IS NOT NULL))"),
        "dispute" => sqlx::query("UPDATE reveals SET status='DISPUTED' WHERE id=$1 AND buyer_id=$2 AND (status IN ('DATA_DELIVERED','REFUND_REQUESTED') OR (status='PAYMENT_VERIFIED' AND missed_deadline))"),
        "report_refund" => sqlx::query("UPDATE reveals SET status='REFUND_REQUESTED' WHERE id=$1 AND seller_id=$2 AND payment_id IS NOT NULL AND status IN ('PAYMENT_VERIFIED','DATA_DELIVERED','DISPUTED')"),
        "confirm_refund" => sqlx::query("UPDATE reveals SET status='REFUND_VERIFIED' WHERE id=$1 AND buyer_id=$2 AND status='REFUND_REQUESTED'"),
        _ => return Err(ApiError::bad("Acción inválida")),
    };
    if q.bind(&id).bind(&account).execute(&mut *tx).await?.rows_affected() == 0 { return Err(ApiError::conflict("La solicitud no permite esa acción")); }
    if r.action == "confirm_refund" {
        let (seller,): (String,) = sqlx::query_as("SELECT seller_id FROM reveals WHERE id=$1").bind(&id).fetch_one(&mut *tx).await?;
        attest::record(&mut tx, &app.cfg, "REFUND_CONFIRMED", &id, &seller).await?;
    }
    tx.commit().await?;
    load(&app, &id, &account).await.map(Json)
}

/// Records silence after the deadline. Sellers cannot hide or postpone it.
pub async fn mark_missed(app: &App) -> ApiResult<()> {
    let mut tx = app.db.begin().await?;
    let missed: Vec<(String, String)> = sqlx::query_as("UPDATE reveals SET missed_deadline=TRUE WHERE status='PAYMENT_VERIFIED' AND deadline_at<$1 AND NOT missed_deadline RETURNING id, seller_id").bind(util::now()).fetch_all(&mut *tx).await?;
    for (id, seller) in missed { attest::record(&mut tx, &app.cfg, "UNRESOLVED_REQUEST", &id, &seller).await?; }
    tx.commit().await?;
    Ok(())
}
