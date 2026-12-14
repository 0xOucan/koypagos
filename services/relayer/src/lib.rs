//! Submits a closed set of KOY contract calls. Callers never supply a target,
//! selector, calldata or value: a job is typed data and this service builds the call.
pub mod chain;
pub mod store;

use alloy::primitives::{B256, U256};
use axum::{body::Bytes, extract::{Path, State}, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}, routing::{get, post}, Json, Router};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use std::sync::Arc;
use store::Store;

/// Nodes refuse transactions above 128 KB.
const MAX_PROOF: usize = 127 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
#[allow(clippy::large_enum_variant)] // handled one at a time, never stored in bulk
pub enum Job {
    Attest { id: B256, subject: B256, event_kind: u8, issued_at: u64, signature: String },
    AddMember { id: B256, commitment: U256, signature: String },
    Endorse { id: B256, topic: B256, root: U256, nullifier: U256, proof: String },
}
impl Job {
    pub fn id(&self) -> String {
        let (p, id) = match self { Self::Attest { id, .. } => ("a", id), Self::AddMember { id, .. } => ("m", id), Self::Endorse { id, .. } => ("e", id) };
        format!("{p}-{}", alloy::hex::encode(id))
    }
    fn valid(&self) -> bool {
        let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
        // SLH-DSA-SHA2-128s: 7,856 bytes.
        let sig = |s: &str| s.len() == 2 * 7856 && hex(s);
        match self {
            Self::Attest { event_kind, signature, .. } => *event_kind <= 5 && sig(signature),
            Self::AddMember { signature, .. } => sig(signature),
            Self::Endorse { proof, .. } => proof.len() <= 2 * MAX_PROOF && hex(proof),
        }
    }
}

#[derive(Clone)]
pub struct Relayer { pub store: Arc<Store>, pub secret: Arc<Vec<u8>> }

fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
fn err(s: StatusCode, code: &str) -> Response { (s, Json(json!({ "error": { "code": code } }))).into_response() }

/// HMAC-SHA256 over `timestamp.body`, valid for 5 minutes. Replays inside the window
/// are harmless because jobs are idempotent by id.
pub fn signature(secret: &[u8], ts: i64, body: &[u8]) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts any key length");
    m.update(format!("{ts}.").as_bytes());
    m.update(body);
    m
}
fn authentic(r: &Relayer, h: &HeaderMap, body: &[u8]) -> bool {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok());
    let Some(ts) = get("x-koy-timestamp").and_then(|t| t.parse::<i64>().ok()) else { return false };
    let Some(sig) = get("x-koy-signature").and_then(|s| alloy::hex::decode(s).ok()) else { return false };
    (now() - ts).abs() <= 300 && signature(&r.secret, ts, body).verify_slice(&sig).is_ok()
}

async fn submit(State(r): State<Relayer>, h: HeaderMap, body: Bytes) -> Response {
    if !authentic(&r, &h, &body) { return err(StatusCode::UNAUTHORIZED, "unauthorized"); }
    let job: Job = match serde_json::from_slice(&body) { Ok(j) => j, Err(_) => return err(StatusCode::BAD_REQUEST, "unknown_job") };
    if !job.valid() { return err(StatusCode::BAD_REQUEST, "invalid_job"); }
    match r.store.enqueue(&job, now()) {
        Ok(Some(s)) => Json(s).into_response(),
        Ok(None) => err(StatusCode::CONFLICT, "id_reused_with_other_data"),
        Err(e) => { tracing::error!(%e, "store"); err(StatusCode::INTERNAL_SERVER_ERROR, "internal") }
    }
}
async fn status(State(r): State<Relayer>, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !authentic(&r, &h, id.as_bytes()) { return err(StatusCode::UNAUTHORIZED, "unauthorized"); }
    match r.store.get(&id) { Ok(Some(s)) => Json(s).into_response(), Ok(None) => err(StatusCode::NOT_FOUND, "not_found"), Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal") }
}
async fn metrics(State(r): State<Relayer>, h: HeaderMap) -> Response {
    if !authentic(&r, &h, b"metrics") { return err(StatusCode::UNAUTHORIZED, "unauthorized"); }
    r.store.counts().map(|c| Json(c).into_response()).unwrap_or_else(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "internal"))
}
async fn ready(State(r): State<Relayer>) -> Response {
    if r.store.counts().is_ok() { "ok".into_response() } else { err(StatusCode::SERVICE_UNAVAILABLE, "store") }
}

pub fn router(r: Relayer) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .route("/jobs", post(submit))
        .route("/jobs/{id}", get(status))
        .route("/metrics", get(metrics))
        .layer(axum::extract::DefaultBodyLimit::max(2 * MAX_PROOF + 4096))
        .with_state(r)
}
