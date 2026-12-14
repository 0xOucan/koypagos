use crate::{auth::Session, error::*, provider::ProviderError, util, App};
use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(sqlx::FromRow, Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Merchant {
    pub id: String,
    pub name: String,
    pub mode: String,
    /// PENDING, PROCESSING, ACTIVE or ERROR. Bank activation can take 5 business days.
    pub recipient_status: String,
    pub recipient_error: Option<String>,
    pub clabe_last4: Option<String>,
    pub created_at: i64,
    #[serde(skip)]
    pub account_id: String,
    #[serde(skip)]
    pub uses_operator_account: bool,
    #[serde(skip)]
    pub recipient_id: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewMerchant {
    /// Legal name of the account holder
    pub name: String,
    /// 18-digit CLABE. Forwarded to Pey; KOY keeps only the last 4 digits.
    pub clabe: Option<String>,
    #[serde(default)]
    pub is_business: bool,
    /// The merchant owns the account and accepts Pey's terms (clause 5.4)
    pub accepts_terms: bool,
}

pub async fn of(app: &App, account: &str) -> ApiResult<Option<Merchant>> {
    Ok(sqlx::query_as("SELECT * FROM merchants WHERE account_id=$1").bind(account).fetch_optional(&app.db).await?)
}
/// The merchant, only if it can receive money in the current mode.
pub async fn receiving(app: &App, account: &str) -> ApiResult<Merchant> {
    of(app, account).await?
        .filter(|m| m.recipient_status == "ACTIVE" && m.mode == app.cfg.provider.mode())
        .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "recipient_not_active", "La cuenta para recibir pagos CoDi aún no está activa"))
}

#[utoipa::path(post, path = "/merchants", tag = "merchants", security(("bearer" = [])), request_body = NewMerchant, responses((status = 200, body = Merchant), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn create(State(app): State<App>, Session(account): Session, Json(r): Json<NewMerchant>) -> ApiResult<Json<Merchant>> {
    let name = crate::text(&r.name, 2, 120, "nombre")?;
    if !r.accepts_terms { return Err(ApiError::bad("Debes confirmar que la cuenta es tuya y aceptar los términos de Pey")); }
    let mode = app.cfg.provider.mode();
    if let Some(m) = of(&app, &account).await? {
        if m.mode == mode && m.recipient_status != "ERROR" { return Err(ApiError::conflict("Ya registraste una cuenta para cobrar")); }
    }
    let operator = mode == "live" && r.clabe.is_none() && app.cfg.operator_accounts.contains(&account);
    if !operator && app.cfg.trial_limit_centavos.is_some() { return Err(ApiError::new(StatusCode::FORBIDDEN, "registration_closed", "Por ahora solo cobran las cuentas de prueba de koy.")); }
    let (recipient, last4) = if operator {
        (crate::provider::Recipient { id: String::new(), status: "ACTIVE".into(), error: None }, None)
    } else {
        let clabe = r.clabe.as_deref().map(str::trim).filter(|c| util::valid_clabe(c)).ok_or_else(|| ApiError::bad("La CLABE no es válida. Revisa los 18 dígitos"))?;
        let rec = app.cfg.provider.register_recipient(&name, clabe, r.is_business).await.map_err(|e| match e {
            ProviderError::Rejected(m) => ApiError::new(StatusCode::BAD_REQUEST, "recipient_rejected", format!("Pey no aceptó la cuenta ({m})")),
            ProviderError::Unknown(m) => { tracing::warn!(error = m, "recipient registration"); ApiError::new(StatusCode::BAD_GATEWAY, "provider_unavailable", "Pey no respondió. Intenta más tarde") }
        })?;
        (rec, Some(clabe[14..].to_owned()))
    };
    let next = (recipient.status != "ACTIVE").then(|| util::now() + 15);
    let m: Merchant = sqlx::query_as(
        "INSERT INTO merchants (id,account_id,name,mode,uses_operator_account,recipient_id,recipient_status,recipient_error,clabe_last4,terms_accepted_at,next_check_at,created_at)
         VALUES ($1,$2,$3,$4,$5,NULLIF($6,''),$7,$8,$9,$10,$11,$10)
         ON CONFLICT (account_id) DO UPDATE SET name=$3,mode=$4,uses_operator_account=$5,recipient_id=NULLIF($6,''),recipient_status=$7,recipient_error=$8,clabe_last4=$9,terms_accepted_at=$10,next_check_at=$11
         RETURNING *",
    ).bind(util::id("mer")).bind(&account).bind(name).bind(mode).bind(operator).bind(recipient.id).bind(recipient.status).bind(recipient.error).bind(last4).bind(util::now()).bind(next)
    .fetch_one(&app.db).await?;
    Ok(Json(m))
}

#[utoipa::path(get, path = "/merchants/me", tag = "merchants", security(("bearer" = [])), responses((status = 200, body = Merchant), (status = 404, body = ErrorBody)))]
pub async fn me(State(app): State<App>, Session(account): Session) -> ApiResult<Json<Merchant>> {
    of(&app, &account).await?.map(Json).ok_or_else(ApiError::not_found)
}

/// Follows bank activation; the webhook usually gets there first.
pub async fn refresh_pending(app: &App) -> ApiResult<()> {
    let due: Vec<(String, String, i64)> = sqlx::query_as("SELECT id, recipient_id, terms_accepted_at FROM merchants WHERE next_check_at<=$1 AND recipient_id IS NOT NULL AND mode=$2 LIMIT 20")
        .bind(util::now()).bind(app.cfg.provider.mode()).fetch_all(&app.db).await?;
    for (id, rid, registered) in due {
        // Some banks activate in seconds, others in days.
        let wait = if util::now() - registered < 3600 { 30 } else { 1800 };
        let (status, error) = match app.cfg.provider.recipient(&rid).await {
            Ok(r) => (Some(r.status), r.error),
            Err(e) => { tracing::warn!(?e, "recipient status"); (None, None) }
        };
        let done = matches!(status.as_deref(), Some("ACTIVE" | "ERROR"));
        sqlx::query("UPDATE merchants SET recipient_status=COALESCE($2,recipient_status), recipient_error=$3, next_check_at=$4 WHERE id=$1")
            .bind(id).bind(status).bind(error).bind((!done).then(|| util::now() + wait)).execute(&app.db).await?;
    }
    Ok(())
}
