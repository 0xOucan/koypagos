pub mod attest;
pub mod auth;
pub mod config;
pub mod error;
pub mod market;
pub mod meet;
pub mod membership;
pub mod merchants;
pub mod payments;
pub mod provider;
pub mod reputation;
pub mod reveal;
pub mod util;

use axum::{extract::{ConnectInfo, DefaultBodyLimit, Request, State}, http::{header, HeaderName, Method, StatusCode}, middleware::{self, Next}, response::Response, routing::get, Json, Router};
use config::Config;
use error::{ApiError, ApiResult};
use serde::Serialize;
use sqlx::PgPool;
use std::{collections::HashMap, net::SocketAddr, sync::{Arc, Mutex}, time::Duration};
use tower_http::cors::{Any, CorsLayer};
use utoipa::{openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme}, Modify, OpenApi, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    pub limits: Arc<Mutex<HashMap<String, (i64, u32)>>>,
}
impl App {
    pub fn new(db: PgPool, cfg: Arc<Config>) -> Self { Self { db, cfg, limits: Arc::default() } }
}

/// Trims and bounds user text, counting characters rather than bytes.
pub fn text(s: &str, min: usize, max: usize, field: &str) -> ApiResult<String> {
    let s = s.trim();
    let n = s.chars().count();
    if n < min || n > max || s.chars().any(|c| c.is_control() && c != '\n') {
        return Err(ApiError::bad(format!("Revisa el campo {field} ({min} a {max} caracteres)")));
    }
    Ok(s.to_owned())
}

#[derive(OpenApi)]
#[openapi(info(title = "KOY API", version = "0.1.0", description = "CoDi charges, a local market and reputation anyone can check on a public blockchain, signed with post-quantum signatures (SLH-DSA). Amounts in MXN centavos, dates in Unix seconds (UTC). `mode: demo` never moves money.", license(name = "Apache-2.0")), servers((url = "/v1")), modifiers(&Bearer))]
struct Doc;
struct Bearer;
impl Modify for Bearer {
    fn modify(&self, o: &mut utoipa::openapi::OpenApi) {
        o.components.get_or_insert_with(Default::default).add_security_scheme("bearer", SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).description(Some("Session token (koyss_) or developer key (koysk_)")).build()));
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicConfig { /// "live" or "demo"
    #[schema(value_type = String)] pub payment_mode: &'static str, pub enrollment_centavos: i64, /// Always false in v0.1: no CURP provider is contracted
    pub identity_verification: bool, pub attestations_onchain: bool, #[schema(value_type = Vec<String>)] pub categories: [&'static str; 10],
    /// Set during a public trial with real money: highest charge allowed, and merchant registration is closed
    pub trial_limit_centavos: Option<i64> }
#[utoipa::path(get, path = "/config", tag = "system", responses((status = 200, body = PublicConfig)))]
async fn public_config(State(app): State<App>) -> Json<PublicConfig> {
    Json(PublicConfig { payment_mode: app.cfg.provider.mode(), enrollment_centavos: app.cfg.enrollment_centavos, identity_verification: false, attestations_onchain: app.cfg.attester.is_some() && app.cfg.relayer.is_some(), categories: market::CATEGORIES, trial_limit_centavos: app.cfg.trial_limit_centavos })
}
async fn readyz(State(app): State<App>) -> ApiResult<&'static str> { sqlx::query("SELECT 1").execute(&app.db).await?; Ok("ok") }

/// Fixed one-minute window per client. Writes and reads have separate budgets.
async fn rate_limit(State(app): State<App>, req: Request, next: Next) -> Result<Response, ApiError> {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string()).unwrap_or_default();
    // Caddy appends the address it saw, so only the last hop is trustworthy.
    let ip = if app.cfg.trust_proxy { req.headers().get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).map(|s| s.trim().to_owned()).unwrap_or(peer) } else { peer };
    let path = req.uri().path();
    if !path.ends_with("/webhooks/pey") {
        let (class, max) = if path.contains("/auth/") { ("auth", 30) } else if req.method() == Method::GET { ("read", 600) } else { ("write", 90) };
        let window = util::now() / 60;
        let mut map = app.limits.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 50_000 { map.retain(|_, v| v.0 == window); }
        let e = map.entry(format!("{class}:{ip}")).or_insert((window, 0));
        if e.0 != window { *e = (window, 0); }
        e.1 += 1;
        if e.1 > max { return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "rate_limited", "Demasiadas solicitudes. Espera un minuto")); }
    }
    Ok(next.run(req).await)
}

pub fn router(app: App) -> (Router, utoipa::openapi::OpenApi) {
    let v1 = OpenApiRouter::new()
        .routes(routes!(public_config))
        .routes(routes!(auth::challenge)).routes(routes!(auth::verify)).routes(routes!(auth::logout))
        .routes(routes!(auth::status)).routes(routes!(payments::enroll))
        .routes(routes!(merchants::create)).routes(routes!(merchants::me))
        .routes(routes!(payments::create, payments::list)).routes(routes!(payments::get)).routes(routes!(payments::events))
        .routes(routes!(payments::checkout)).routes(routes!(payments::demo_pay)).routes(routes!(payments::webhook))
        .routes(routes!(market::browse, market::create)).routes(routes!(market::get, market::patch))
        .routes(routes!(market::report)).routes(routes!(market::make_offer)).routes(routes!(market::offers)).routes(routes!(market::act_offer))
        .routes(routes!(reveal::create, reveal::list)).routes(routes!(reveal::get)).routes(routes!(reveal::authorize)).routes(routes!(reveal::act))
        .routes(routes!(reputation::get)).routes(routes!(reputation::review))
        .routes(routes!(meet::points)).routes(routes!(meet::suggest))
        .routes(routes!(membership::join, membership::group)).routes(routes!(membership::endorsements))
        .routes(routes!(auth::create_key)).routes(routes!(auth::revoke_key)).routes(routes!(auth::usage))
        .layer(DefaultBodyLimit::max(64 * 1024));
    // A proof is about 120 KB.
    let proofs = OpenApiRouter::new().routes(routes!(membership::endorse)).layer(DefaultBodyLimit::max(256 * 1024));
    let photos = OpenApiRouter::new().routes(routes!(market::put_photo, market::photo)).layer(DefaultBodyLimit::max(8 * 1024 * 1024));
    let (router, mut api) = OpenApiRouter::with_openapi(Doc::openapi()).merge(v1).merge(photos).merge(proofs).split_for_parts();
    api.servers.get_or_insert_default();
    // Handler names repeat across modules; OpenAPI ids must be unique.
    for item in api.paths.paths.values_mut() {
        for op in [&mut item.get, &mut item.post, &mut item.put, &mut item.patch, &mut item.delete].into_iter().flatten() {
            let tag = op.tags.as_ref().and_then(|t| t.first()).cloned().unwrap_or_default();
            op.operation_id = op.operation_id.take().map(|id| format!("{tag}_{id}"));
        }
    }
    let spec = api.clone();
    // No cookies are used, so an open CORS policy grants nothing by itself.
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, HeaderName::from_static("idempotency-key")]).expose_headers([HeaderName::from_static("x-request-id")]);
    let r = Router::new()
        .nest("/v1", router)
        .route("/openapi.json", get(move || async move { Json(spec) }))
        .layer(middleware::from_fn_with_state(app.clone(), rate_limit))
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(readyz))
        .fallback(|| async { ApiError::not_found() })
        .layer(middleware::from_fn(error::request_id))
        .layer(cors)
        .with_state(app);
    (r, api)
}

/// Single background loop. Every step is idempotent, so a crash only delays work.
pub async fn worker(app: App) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().expect("http client");
    let mut tick = tokio::time::interval(Duration::from_secs(3));
    loop {
        tick.tick().await;
        if let Err(e) = payments::reconcile_due(&app).await { tracing::error!(?e, "reconcile_due"); }
        if let Err(e) = merchants::refresh_pending(&app).await { tracing::error!(?e, "refresh_pending"); }
        if let Err(e) = reveal::mark_missed(&app).await { tracing::error!(?e, "mark_missed"); }
        if let Err(e) = attest::relay(&app.db, &app.cfg, &http).await { tracing::error!(?e, "relay"); }
        for q in ["DELETE FROM challenges WHERE expires_at<$1", "DELETE FROM sessions WHERE expires_at<$1"] {
            if let Err(e) = sqlx::query(q).bind(util::now()).execute(&app.db).await { tracing::error!(%e, "cleanup"); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn openapi_operation_ids_are_unique() {
        let cfg = Config { bind: String::new(), database_url: String::new(), provider: provider::Provider::demo(), operator_recipient: None, operator_accounts: vec![], trial_limit_centavos: None, enrollment_centavos: 1, issuer_secret: vec![0; 32], attester: None, relayer: None, trust_proxy: false };
        let (_, api) = router(App::new(PgPool::connect_lazy("postgres://x/x").unwrap(), Arc::new(cfg)));
        let mut ids: Vec<_> = api.paths.paths.values().flat_map(|i| [&i.get, &i.post, &i.put, &i.patch, &i.delete]).flatten().filter_map(|o| o.operation_id.clone()).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert!(n > 35 && ids.len() == n);
    }
}
