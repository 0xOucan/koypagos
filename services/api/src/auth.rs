//! Passwordless accounts: the client proves possession of an Ed25519 key.
use crate::{error::*, util, App};
use axum::{extract::{FromRequestParts, Path, State}, http::request::Parts, Json};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const SESSION_SECS: i64 = 30 * 86400;
pub const SCOPES: [&str; 3] = ["payments:write", "payments:read", "listings:read"];

/// Public account id: first 160 bits of SHA-256(auth key). Clients can recompute it.
pub fn account_id(auth_key: &[u8; 32]) -> String {
    format!("koy_{}", &util::sha256_hex(auth_key)[..40])
}

/// First-party session. Developer keys are not accepted here.
pub struct Session(pub String);
/// Session or developer key; handlers must check a scope.
pub struct Caller { pub account: String, scopes: Option<Vec<String>> }

impl Caller {
    pub fn require(&self, scope: &str) -> ApiResult<&str> {
        match &self.scopes {
            Some(s) if !s.iter().any(|x| x == scope) => Err(ApiError::forbidden(format!("La llave no tiene el permiso {scope}"))),
            _ => Ok(&self.account),
        }
    }
}

fn bearer(p: &Parts) -> ApiResult<&str> {
    p.headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or_else(ApiError::unauthorized)
}

impl FromRequestParts<App> for Caller {
    type Rejection = ApiError;
    async fn from_request_parts(p: &mut Parts, app: &App) -> ApiResult<Self> {
        let token = bearer(p)?;
        let hash = util::sha256_hex(token);
        if token.starts_with("koysk_") {
            let row: Option<(String, Vec<String>)> = sqlx::query_as(
                "UPDATE developer_keys k SET calls=calls+1, last_used_at=$2 FROM accounts a
                 WHERE key_hash=$1 AND revoked_at IS NULL AND a.id=k.account_id AND a.suspended_at IS NULL RETURNING k.account_id, k.scopes",
            ).bind(hash).bind(util::now()).fetch_optional(&app.db).await?;
            return row.map(|(account, s)| Self { account, scopes: Some(s) }).ok_or_else(ApiError::unauthorized);
        }
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT s.account_id FROM sessions s JOIN accounts a ON a.id=s.account_id WHERE token_hash=$1 AND expires_at>$2 AND a.suspended_at IS NULL",
        ).bind(hash).bind(util::now()).fetch_optional(&app.db).await?;
        row.map(|(account,)| Self { account, scopes: None }).ok_or_else(ApiError::unauthorized)
    }
}
impl FromRequestParts<App> for Session {
    type Rejection = ApiError;
    async fn from_request_parts(p: &mut Parts, app: &App) -> ApiResult<Self> {
        let c = Caller::from_request_parts(p, app).await?;
        if c.scopes.is_some() { return Err(ApiError::forbidden("Esta operación requiere una sesión, no una llave de API")); }
        Ok(Self(c.account))
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeReq { /// Ed25519 public key, hex
    pub auth_key: String }
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeRes { /// Sign this exact text
    pub message: String, pub challenge: String }

pub fn login_message(challenge: &str) -> String { format!("KOY inicio de sesion v1\n{challenge}") }
pub fn enc_key_message(enc_key: &str) -> String { format!("KOY llave de cifrado v1\n{enc_key}") }
pub fn hybrid_key_message(enc_key: &str, hybrid_key: &str) -> String { format!("KOY llave de cifrado v2\n{enc_key}\n{hybrid_key}") }

#[utoipa::path(post, path = "/auth/challenge", tag = "identity", request_body = ChallengeReq, responses((status = 200, body = ChallengeRes), (status = 400, body = ErrorBody)))]
pub async fn challenge(State(app): State<App>, Json(r): Json<ChallengeReq>) -> ApiResult<Json<ChallengeRes>> {
    util::unhex::<32>(&r.auth_key).ok_or_else(|| ApiError::bad("authKey inválida"))?;
    let challenge = util::secret("ch");
    sqlx::query("INSERT INTO challenges VALUES ($1,$2,$3)").bind(&challenge).bind(r.auth_key.to_lowercase()).bind(util::now() + 300).execute(&app.db).await?;
    Ok(Json(ChallengeRes { message: login_message(&challenge), challenge }))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReq {
    pub challenge: String,
    pub signature: String,
    /// X25519 public key, hex, for end-to-end encrypted contact data. Its unused top bit is set when there is also a hybridKey
    pub enc_key: String,
    /// Ed25519 signature binding encKey to this account
    pub enc_key_signature: String,
    /// X-Wing public key (ML-KEM-768 + X25519), 1216 bytes, hex. Apps that predate it omit it
    pub hybrid_key: Option<String>,
    /// Ed25519 signature binding hybridKey and encKey to this account
    pub hybrid_key_signature: Option<String>,
}
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionRes { pub token: String, pub account_id: String, pub expires_at: i64 }

fn check(key: &[u8; 32], msg: &str, sig: &str) -> bool {
    let (Ok(k), Some(s)) = (VerifyingKey::from_bytes(key), util::unhex::<64>(sig)) else { return false };
    k.verify_strict(msg.as_bytes(), &Signature::from_bytes(&s)).is_ok()
}

#[utoipa::path(post, path = "/auth/verify", tag = "identity", request_body = VerifyReq, responses((status = 200, body = SessionRes), (status = 401, body = ErrorBody)))]
pub async fn verify(State(app): State<App>, Json(r): Json<VerifyReq>) -> ApiResult<Json<SessionRes>> {
    // Single use: the challenge is consumed whether or not the signature is valid.
    let row: Option<(String,)> = sqlx::query_as("DELETE FROM challenges WHERE challenge=$1 AND expires_at>$2 RETURNING auth_key").bind(&r.challenge).bind(util::now()).fetch_optional(&app.db).await?;
    let auth_key = row.ok_or_else(ApiError::unauthorized)?.0;
    let raw = util::unhex::<32>(&auth_key).ok_or_else(ApiError::unauthorized)?;
    let enc = r.enc_key.to_lowercase();
    if util::unhex::<32>(&enc).is_none() || !check(&raw, &login_message(&r.challenge), &r.signature) || !check(&raw, &enc_key_message(&enc), &r.enc_key_signature) {
        return Err(ApiError::unauthorized());
    }
    let hybrid = match (&r.hybrid_key, &r.hybrid_key_signature) {
        (None, None) => None,
        (Some(k), Some(s)) if util::unhex::<1216>(k).is_some() && check(&raw, &hybrid_key_message(&enc, k), s) => Some((k, s)),
        _ => return Err(ApiError::unauthorized()),
    };
    let id = account_id(&raw);
    sqlx::query("INSERT INTO accounts (id,auth_key,enc_key,enc_key_sig,created_at,hybrid_key,hybrid_key_sig) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (id) DO UPDATE SET enc_key=$3, enc_key_sig=$4, hybrid_key=$6, hybrid_key_sig=$7")
        .bind(&id).bind(&auth_key).bind(&enc).bind(&r.enc_key_signature).bind(util::now()).bind(hybrid.map(|h| h.0)).bind(hybrid.map(|h| h.1)).execute(&app.db).await?;
    let (token, expires_at) = (util::secret("koyss"), util::now() + SESSION_SECS);
    sqlx::query("INSERT INTO sessions VALUES ($1,$2,$3)").bind(util::sha256_hex(&token)).bind(&id).bind(expires_at).execute(&app.db).await?;
    Ok(Json(SessionRes { token, account_id: id, expires_at }))
}

#[utoipa::path(post, path = "/auth/logout", tag = "identity", security(("bearer" = [])), responses((status = 204)))]
pub async fn logout(State(app): State<App>, Session(account): Session) -> ApiResult<axum::http::StatusCode> {
    sqlx::query("DELETE FROM sessions WHERE account_id=$1").bind(account).execute(&app.db).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IdentityStatus {
    pub account_id: String,
    /// REGISTERED, PAYMENT_ACTIVATED, MERCHANT_AUTHORIZED. IDENTITY_VERIFIED is never issued in v0.1.
    pub assurances: Vec<&'static str>,
    pub enrollment_centavos: i64,
    pub merchant_id: Option<String>,
}

#[utoipa::path(get, path = "/identity/status", tag = "identity", security(("bearer" = [])), responses((status = 200, body = IdentityStatus)))]
pub async fn status(State(app): State<App>, Session(account): Session) -> ApiResult<Json<IdentityStatus>> {
    let (activated, merchant, rstatus): (Option<i64>, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT a.activated_at, m.id, m.recipient_status FROM accounts a LEFT JOIN merchants m ON m.account_id=a.id WHERE a.id=$1",
    ).bind(&account).fetch_one(&app.db).await?;
    let mut assurances = vec!["REGISTERED"];
    if activated.is_some() { assurances.push("PAYMENT_ACTIVATED"); }
    if rstatus.as_deref() == Some("ACTIVE") { assurances.push("MERCHANT_AUTHORIZED"); }
    Ok(Json(IdentityStatus { account_id: account, assurances, enrollment_centavos: app.cfg.enrollment_centavos, merchant_id: merchant }))
}

pub async fn require_activated(app: &App, account: &str) -> ApiResult<()> {
    let (ok,): (bool,) = sqlx::query_as("SELECT activated_at IS NOT NULL FROM accounts WHERE id=$1").bind(account).fetch_one(&app.db).await?;
    if ok { Ok(()) } else { Err(ApiError::new(axum::http::StatusCode::FORBIDDEN, "enrollment_required", "Activa tu cuenta con el pago de inscripción para usar el mercado")) }
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewKey { pub name: String, /// payments:write, payments:read, listings:read
    pub scopes: Vec<String> }
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedKey { pub id: String, /// Shown only once
    pub api_key: String }
#[derive(Serialize, sqlx::FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeyUsage { pub id: String, pub name: String, pub scopes: Vec<String>, pub calls: i64, pub created_at: i64, pub last_used_at: Option<i64>, pub revoked_at: Option<i64> }

#[utoipa::path(post, path = "/developers/keys", tag = "developers", security(("bearer" = [])), request_body = NewKey, responses((status = 200, body = CreatedKey), (status = 400, body = ErrorBody)))]
pub async fn create_key(State(app): State<App>, Session(account): Session, Json(r): Json<NewKey>) -> ApiResult<Json<CreatedKey>> {
    let name = crate::text(&r.name, 1, 60, "nombre")?;
    if r.scopes.is_empty() || r.scopes.iter().any(|s| !SCOPES.contains(&s.as_str())) { return Err(ApiError::bad("Permisos inválidos")); }
    let (id, api_key) = (util::id("key"), util::secret("koysk"));
    sqlx::query("INSERT INTO developer_keys (id,account_id,name,key_hash,scopes,created_at) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(&id).bind(account).bind(name).bind(util::sha256_hex(&api_key)).bind(&r.scopes).bind(util::now()).execute(&app.db).await?;
    Ok(Json(CreatedKey { id, api_key }))
}
#[utoipa::path(delete, path = "/developers/keys/{id}", tag = "developers", security(("bearer" = [])), params(("id" = String, Path)), responses((status = 204), (status = 404, body = ErrorBody)))]
pub async fn revoke_key(State(app): State<App>, Session(account): Session, Path(id): Path<String>) -> ApiResult<axum::http::StatusCode> {
    let n = sqlx::query("UPDATE developer_keys SET revoked_at=$3 WHERE id=$1 AND account_id=$2 AND revoked_at IS NULL").bind(id).bind(account).bind(util::now()).execute(&app.db).await?.rows_affected();
    if n == 0 { Err(ApiError::not_found()) } else { Ok(axum::http::StatusCode::NO_CONTENT) }
}
#[utoipa::path(get, path = "/developers/usage", tag = "developers", security(("bearer" = [])), responses((status = 200, body = Vec<KeyUsage>)))]
pub async fn usage(State(app): State<App>, Session(account): Session) -> ApiResult<Json<Vec<KeyUsage>>> {
    Ok(Json(sqlx::query_as("SELECT id,name,scopes,calls,created_at,last_used_at,revoked_at FROM developer_keys WHERE account_id=$1 ORDER BY created_at DESC").bind(account).fetch_all(&app.db).await?))
}
