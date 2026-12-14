//! Anonymous endorsements. Joining is authenticated; endorsing is not, so the API
//! never learns which member sent a proof (it does see an IP address).
use crate::{auth::{require_activated, Session}, error::*, meet, util, App};
use alloy::{primitives::{keccak256, U256}, sol_types::SolValue};
use axum::{extract::{Path, State}, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupInfo {
    /// Semaphore commitments in onchain order. Check the root onchain if you do not trust this list.
    pub members: Vec<String>,
    pub chain_id: u64,
    pub contract: String,
}
fn contract(app: &App) -> ApiResult<(u64, alloy::primitives::Address)> {
    app.cfg.attester.as_ref().and_then(|a| Some((a.chain_id, a.members?))).ok_or_else(|| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "onchain_disabled", "Los respaldos anónimos no están disponibles"))
}

#[utoipa::path(get, path = "/membership", tag = "membership", responses((status = 200, body = GroupInfo), (status = 503, body = ErrorBody)))]
pub async fn group(State(app): State<App>) -> ApiResult<Json<GroupInfo>> {
    let (chain_id, contract) = contract(&app)?;
    let rows: Vec<(String,)> = sqlx::query_as("SELECT commitment FROM members WHERE relay_status='CONFIRMED' ORDER BY block, created_at").fetch_all(&app.db).await?;
    Ok(Json(GroupInfo { members: rows.into_iter().map(|r| r.0).collect(), chain_id, contract: contract.to_string() }))
}

#[derive(Deserialize, ToSchema)]
pub struct Join { /// Semaphore identity commitment, decimal
    pub commitment: String }
#[utoipa::path(post, path = "/membership", tag = "membership", security(("bearer" = [])), request_body = Join, responses((status = 204), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn join(State(app): State<App>, Session(account): Session, Json(r): Json<Join>) -> ApiResult<StatusCode> {
    contract(&app)?;
    require_activated(&app, &account).await?;
    let c = r.commitment.parse::<U256>().ok().filter(|c| !c.is_zero()).ok_or_else(|| ApiError::bad("Compromiso inválido"))?.to_string();
    sqlx::query("INSERT INTO members (account_id,commitment,created_at) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(&account).bind(&c).bind(util::now()).execute(&app.db).await?;
    let mine: Option<(String,)> = sqlx::query_as("SELECT commitment FROM members WHERE account_id=$1").bind(account).fetch_optional(&app.db).await?;
    if mine.is_some_and(|m| m.0 == c) { Ok(StatusCode::NO_CONTENT) } else { Err(ApiError::conflict("La cuenta ya tiene otra identidad registrada")) }
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Proof { pub merkle_tree_depth: u32, pub merkle_tree_root: String, pub nullifier: String, pub scope: String, pub points: Vec<String> }

#[utoipa::path(post, path = "/meet/points/{id}/endorse", tag = "membership", params(("id" = String, Path)), request_body = Proof, responses((status = 202), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn endorse(State(app): State<App>, Path(id): Path<String>, Json(p): Json<Proof>) -> ApiResult<StatusCode> {
    let (chain_id, contract) = contract(&app)?;
    if !meet::exists(&id) { return Err(ApiError::not_found()); }
    let topic = keccak256(format!("meet:{id}"));
    let scope = U256::from_be_bytes(keccak256((U256::from(chain_id), contract, topic).abi_encode()).0);
    let num = |s: &str| s.parse::<U256>().map_err(|_| ApiError::bad("Prueba inválida"));
    let (root, nullifier) = (num(&p.merkle_tree_root)?, num(&p.nullifier)?);
    if num(&p.scope)? != scope || p.points.len() != 8 || !(1..=32).contains(&p.merkle_tree_depth) { return Err(ApiError::bad("La prueba no corresponde a este lugar")); }
    let points = p.points.iter().map(|x| num(x)).collect::<ApiResult<Vec<_>>>()?;
    // The proof itself is checked by the Semaphore contract, first in simulation.
    let nullifier = nullifier.to_string();
    let job = json!({ "kind": "endorse", "id": util::sha256_hex(format!("{nullifier}|{root}|{}", p.points.join(","))), "topic": topic, "depth": U256::from(p.merkle_tree_depth), "root": root, "nullifier": num(&nullifier)?, "scope": scope, "points": points }).to_string();
    // A failed attempt may be replaced: a bogus proof must not burn someone's nullifier.
    let n = sqlx::query("INSERT INTO endorsements (nullifier,point_id,job,created_at) VALUES ($1,$2,$3,$4)
         ON CONFLICT (nullifier) DO UPDATE SET job=$3, relay_status='QUEUED', tx_hash=NULL, attempts=0, next_try_at=0 WHERE endorsements.relay_status='FAILED'")
        .bind(nullifier).bind(id).bind(job).bind(util::now()).execute(&app.db).await?.rows_affected();
    if n == 0 { Err(ApiError::conflict("Ya respaldaste este lugar")) } else { Ok(StatusCode::ACCEPTED) }
}

/// Confirmed anonymous endorsements per meeting point.
#[utoipa::path(get, path = "/meet/endorsements", tag = "membership", responses((status = 200, body = BTreeMap<String, i64>)))]
pub async fn endorsements(State(app): State<App>) -> ApiResult<Json<BTreeMap<String, i64>>> {
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT point_id, COUNT(*) FROM endorsements WHERE relay_status='CONFIRMED' GROUP BY point_id").fetch_all(&app.db).await?;
    Ok(Json(rows.into_iter().collect()))
}
