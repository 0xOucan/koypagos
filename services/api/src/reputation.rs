use crate::{attest, auth::Session, error::*, util, App};
use axum::{extract::{Path, State}, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Reputation {
    pub account_id: String,
    /// Pseudonymous subject used onchain (keccak256 of `koy:subject:` and the account id, so anyone can compute it).
    /// `countsOf(subject)` on the registry returns the same counters without trusting this API.
    pub subject: String,
    /// Count per fact, only from the current mode: simulated payments never add to real reputation. Buying a contact is never counted as a completed job.
    pub counts: BTreeMap<String, i64>,
    pub reviews: i64,
    pub average_rating: Option<f64>,
    pub recent_reviews: Vec<Review>,
    pub events: Vec<Fact>,
}
#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Review { pub rating: i32, pub comment: String, pub event_kind: String, pub created_at: i64 }
#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Fact { pub uid: String, pub kind: String, pub mode: String, pub created_at: i64, /// QUEUED, SENT, CONFIRMED or FAILED
    pub relay_status: String, pub tx_hash: Option<String> }

#[utoipa::path(get, path = "/reputation/{account_id}", tag = "reputation", params(("account_id" = String, Path)), responses((status = 200, body = Reputation), (status = 404, body = ErrorBody)))]
pub async fn get(State(app): State<App>, Path(account): Path<String>) -> ApiResult<Json<Reputation>> {
    sqlx::query("SELECT 1 FROM accounts WHERE id=$1").bind(&account).fetch_optional(&app.db).await?.ok_or_else(ApiError::not_found)?;
    let counts: Vec<(String, i64)> = sqlx::query_as("SELECT kind, COUNT(*) FROM reputation_events WHERE subject_id=$1 AND mode=$2 GROUP BY kind").bind(&account).bind(app.cfg.provider.mode()).fetch_all(&app.db).await?;
    let (reviews, average_rating): (i64, Option<f64>) = sqlx::query_as("SELECT COUNT(*), AVG(rating)::float8 FROM reviews WHERE subject_id=$1").bind(&account).fetch_one(&app.db).await?;
    let recent_reviews = sqlx::query_as("SELECT rating,comment,event_kind,created_at FROM reviews WHERE subject_id=$1 ORDER BY created_at DESC LIMIT 20").bind(&account).fetch_all(&app.db).await?;
    let events = sqlx::query_as("SELECT uid,kind,mode,created_at,relay_status,tx_hash FROM reputation_events WHERE subject_id=$1 ORDER BY created_at DESC LIMIT 50").bind(&account).fetch_all(&app.db).await?;
    Ok(Json(Reputation { subject: crate::attest::subject_of(&account), account_id: account, counts: counts.into_iter().collect(), reviews, average_rating, recent_reviews, events }))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewReview { /// Completed offer or delivered contact request you took part in
    pub event_id: String, pub rating: i32, #[serde(default)] pub comment: String }
#[utoipa::path(post, path = "/reputation/reviews", tag = "reputation", security(("bearer" = [])), request_body = NewReview, responses((status = 204), (status = 409, body = ErrorBody)))]
pub async fn review(State(app): State<App>, Session(author): Session, Json(r): Json<NewReview>) -> ApiResult<StatusCode> {
    if !(1..=5).contains(&r.rating) { return Err(ApiError::bad("Califica de 1 a 5")); }
    let comment = crate::text(&r.comment, 0, 400, "comentario")?;
    // Eligibility comes from a finished event between the two parties, never from the client.
    let (kind, subject): (String, String) = sqlx::query_as(
        "SELECT 'OFFER', CASE WHEN buyer_id=$2 THEN seller_id ELSE buyer_id END FROM offers WHERE id=$1 AND status='COMPLETED' AND $2 IN (buyer_id,seller_id)
         UNION ALL SELECT 'REVEAL', seller_id FROM reveals WHERE id=$1 AND buyer_id=$2 AND (envelope IS NOT NULL OR missed_deadline)",
    ).bind(&r.event_id).bind(&author).fetch_optional(&app.db).await?.ok_or_else(|| ApiError::conflict("Solo puedes calificar operaciones terminadas"))?;
    let mut tx = app.db.begin().await?;
    let id = util::id("rvw");
    let n = sqlx::query("INSERT INTO reviews VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING").bind(&id).bind(r.event_id).bind(kind).bind(author).bind(&subject).bind(r.rating).bind(comment).bind(util::now()).execute(&mut *tx).await?.rows_affected();
    if n == 0 { return Err(ApiError::conflict("Ya calificaste esta operación")); }
    attest::record(&mut tx, &app.cfg, "REVIEW_RECEIVED", &id, &subject).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
