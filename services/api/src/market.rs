use crate::{attest, auth::{require_activated, Session}, error::*, util, App};
use axum::{body::Bytes, extract::{Path, Query, State}, http::{header, StatusCode}, response::{IntoResponse, Response}, Json};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

pub const CATEGORIES: [&str; 10] = ["hogar", "ropa", "electronica", "bicicletas", "alimentos", "reparaciones", "belleza", "clases", "transporte", "otros"];

#[derive(sqlx::FromRow, Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub id: String,
    /// Seller pseudonym
    pub account_id: String,
    /// GOODS or SERVICES
    pub kind: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub condition: Option<String>,
    pub price_centavos: i64,
    /// Neighbourhood-level zone, never an address
    pub area: String,
    /// 0 = the seller answers contact requests for free
    pub contact_price_centavos: i64,
    pub status: String,
    pub has_photo: bool,
    pub created_at: i64,
}
macro_rules! listing { ($tail:literal) => { concat!("SELECT id,account_id,kind,title,description,category,condition,price_centavos,area,contact_price_centavos,status,photo IS NOT NULL AS has_photo,created_at FROM listings ", $tail) } }

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Filter { /// Text in title or description
    pub q: Option<String>, pub kind: Option<String>, pub category: Option<String>, /// createdAt of the last item seen
    pub before: Option<i64>, /// Seller account id
    pub seller: Option<String> }

#[utoipa::path(get, path = "/listings", tag = "marketplace", params(Filter), responses((status = 200, body = Vec<Listing>)))]
pub async fn browse(State(app): State<App>, Query(f): Query<Filter>) -> ApiResult<Json<Vec<Listing>>> {
    let like = f.q.map(|q| format!("%{}%", q.chars().take(60).collect::<String>().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
    Ok(Json(sqlx::query_as(listing!("WHERE status='ACTIVE' AND ($1::text IS NULL OR title ILIKE $1 OR description ILIKE $1) AND ($2::text IS NULL OR kind=$2) AND ($3::text IS NULL OR category=$3) AND ($4::bigint IS NULL OR created_at<$4) AND ($5::text IS NULL OR account_id=$5) ORDER BY created_at DESC LIMIT 30"))
        .bind(like).bind(f.kind).bind(f.category).bind(f.before).bind(f.seller).fetch_all(&app.db).await?))
}
pub async fn load(app: &App, id: &str) -> ApiResult<Listing> {
    sqlx::query_as(listing!("WHERE id=$1 AND status<>'REMOVED'")).bind(id).fetch_optional(&app.db).await?.ok_or_else(ApiError::not_found)
}
#[utoipa::path(get, path = "/listings/{id}", tag = "marketplace", params(("id" = String, Path)), responses((status = 200, body = Listing), (status = 404, body = ErrorBody)))]
pub async fn get(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Listing>> { load(&app, &id).await.map(Json) }

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewListing {
    pub kind: String, pub title: String, pub description: String, pub category: String,
    /// GOODS only: NEW, GOOD or USED
    pub condition: Option<String>,
    pub price_centavos: i64, pub area: String,
    #[serde(default)] pub contact_price_centavos: i64,
}
/// Public text must not leak the contact details people would pay to see.
fn no_contact(s: &str) -> ApiResult<()> {
    let digits = s.chars().filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')')).fold((0, 0), |(run, max), c| { let r = if c.is_ascii_digit() { run + 1 } else { 0 }; (r, max.max(r)) }).1;
    if digits >= 10 || s.contains('@') { Err(ApiError::bad("No publiques teléfonos ni correos: se comparten de forma privada")) } else { Ok(()) }
}
#[utoipa::path(post, path = "/listings", tag = "marketplace", security(("bearer" = [])), request_body = NewListing, responses((status = 200, body = Listing), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn create(State(app): State<App>, Session(account): Session, Json(r): Json<NewListing>) -> ApiResult<Json<Listing>> {
    require_activated(&app, &account).await?;
    let (title, description, area) = (crate::text(&r.title, 3, 80, "título")?, crate::text(&r.description, 10, 1500, "descripción")?, crate::text(&r.area, 2, 60, "zona")?);
    for s in [&title, &description, &area] { no_contact(s)?; }
    let goods = match r.kind.as_str() { "GOODS" => true, "SERVICES" => false, _ => return Err(ApiError::bad("Tipo inválido")) };
    let condition = r.condition.filter(|_| goods);
    if goods && !matches!(condition.as_deref(), Some("NEW" | "GOOD" | "USED")) { return Err(ApiError::bad("Indica el estado del artículo")); }
    if !CATEGORIES.contains(&r.category.as_str()) { return Err(ApiError::bad("Categoría inválida")); }
    if !(0..=100_000_000).contains(&r.price_centavos) || !(0..=50_000).contains(&r.contact_price_centavos) { return Err(ApiError::bad("Precio fuera de rango (contacto: máximo $500)")); }
    // Paid contact goes straight to the seller's own bank account.
    if let Some(max) = app.cfg.trial_limit_centavos.filter(|max| r.contact_price_centavos > *max) { return Err(ApiError::bad(format!("En esta prueba el contacto cuesta ${} como máximo", koy_core::money::centavos_to_pesos(max)))); }
    if r.contact_price_centavos > 0 { crate::merchants::receiving(&app, &account).await?; }
    let id = util::id("lst");
    sqlx::query("INSERT INTO listings (id,account_id,kind,title,description,category,condition,price_centavos,area,contact_price_centavos,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind(&id).bind(account).bind(r.kind).bind(title).bind(description).bind(r.category).bind(condition).bind(r.price_centavos).bind(area).bind(r.contact_price_centavos).bind(util::now()).execute(&app.db).await?;
    load(&app, &id).await.map(Json)
}
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchListing { pub price_centavos: Option<i64>, /// ACTIVE, PAUSED or CLOSED
    pub status: Option<String> }
#[utoipa::path(patch, path = "/listings/{id}", tag = "marketplace", security(("bearer" = [])), params(("id" = String, Path)), request_body = PatchListing, responses((status = 200, body = Listing), (status = 404, body = ErrorBody)))]
pub async fn patch(State(app): State<App>, Session(account): Session, Path(id): Path<String>, Json(r): Json<PatchListing>) -> ApiResult<Json<Listing>> {
    if r.price_centavos.is_some_and(|p| !(0..=100_000_000).contains(&p)) || r.status.as_deref().is_some_and(|s| !matches!(s, "ACTIVE" | "PAUSED" | "CLOSED")) { return Err(ApiError::bad("Cambio inválido")); }
    let n = sqlx::query("UPDATE listings SET price_centavos=COALESCE($3,price_centavos), status=COALESCE($4,status) WHERE id=$1 AND account_id=$2 AND status<>'REMOVED'").bind(&id).bind(account).bind(r.price_centavos).bind(r.status).execute(&app.db).await?.rows_affected();
    if n == 0 { return Err(ApiError::not_found()); }
    load(&app, &id).await.map(Json)
}

/// Decodes and re-encodes, which drops EXIF, GPS and anything else that is not pixels.
fn clean_photo(body: &[u8]) -> Option<Vec<u8>> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(body)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(6000), Some(6000), Some(160 << 20));
    r.limits(limits);
    let img = r.decode().ok()?.thumbnail(1200, 1200).to_rgb8();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&img).ok()?;
    Some(out)
}
#[utoipa::path(put, path = "/listings/{id}/photo", tag = "marketplace", security(("bearer" = [])), params(("id" = String, Path)), request_body(content = Vec<u8>, content_type = "image/jpeg"), responses((status = 204), (status = 400, body = ErrorBody)))]
pub async fn put_photo(State(app): State<App>, Session(account): Session, Path(id): Path<String>, body: Bytes) -> ApiResult<StatusCode> {
    let l = load(&app, &id).await?;
    if l.account_id != account { return Err(ApiError::not_found()); }
    let photo = tokio::task::spawn_blocking(move || clean_photo(&body)).await.ok().flatten().ok_or_else(|| ApiError::bad("La foto debe ser JPEG, PNG o WebP"))?;
    sqlx::query("UPDATE listings SET photo=$2 WHERE id=$1").bind(id).bind(photo).execute(&app.db).await?;
    Ok(StatusCode::NO_CONTENT)
}
#[utoipa::path(get, path = "/listings/{id}/photo", tag = "marketplace", params(("id" = String, Path)), responses((status = 200, content_type = "image/jpeg"), (status = 404, body = ErrorBody)))]
pub async fn photo(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Response> {
    let row: Option<(Option<Vec<u8>>,)> = sqlx::query_as("SELECT photo FROM listings WHERE id=$1 AND status<>'REMOVED'").bind(id).fetch_optional(&app.db).await?;
    let bytes = row.and_then(|r| r.0).ok_or_else(ApiError::not_found)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "public, max-age=3600"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], bytes).into_response())
}

#[derive(Deserialize, ToSchema)]
pub struct Report { pub reason: String }
#[utoipa::path(post, path = "/listings/{id}/report", tag = "marketplace", security(("bearer" = [])), params(("id" = String, Path)), request_body = Report, responses((status = 204)))]
pub async fn report(State(app): State<App>, Session(account): Session, Path(id): Path<String>, Json(r): Json<Report>) -> ApiResult<StatusCode> {
    load(&app, &id).await?;
    sqlx::query("INSERT INTO abuse_reports VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING").bind(util::id("rep")).bind(id).bind(account).bind(crate::text(&r.reason, 3, 500, "motivo")?).bind(util::now()).execute(&app.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub id: String, pub listing_id: String, pub listing_title: String, pub listing_kind: String, pub seller_id: String, pub buyer_id: String,
    pub amount_centavos: i64, pub message: String, /// OPEN, ACCEPTED, REJECTED, WITHDRAWN, COMPLETED
    pub status: String, pub meeting_point_id: Option<String>, pub buyer_done: bool, pub seller_done: bool, pub created_at: i64,
}
macro_rules! offer { ($tail:literal) => { concat!("SELECT o.id,o.listing_id,l.title AS listing_title,l.kind AS listing_kind,o.seller_id,o.buyer_id,o.amount_centavos,o.message,o.status,o.meeting_point_id,o.buyer_done,o.seller_done,o.created_at FROM offers o JOIN listings l ON l.id=o.listing_id ", $tail) } }

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewOffer { pub amount_centavos: i64, #[serde(default)] pub message: String, /// From GET /meet/points
    pub meeting_point_id: Option<String> }
#[utoipa::path(post, path = "/listings/{id}/offers", tag = "marketplace", security(("bearer" = [])), params(("id" = String, Path)), request_body = NewOffer, responses((status = 200, body = Offer), (status = 400, body = ErrorBody)))]
pub async fn make_offer(State(app): State<App>, Session(account): Session, Path(id): Path<String>, Json(r): Json<NewOffer>) -> ApiResult<Json<Offer>> {
    require_activated(&app, &account).await?;
    let l = load(&app, &id).await?;
    if l.status != "ACTIVE" { return Err(ApiError::conflict("La publicación ya no está activa")); }
    if l.account_id == account { return Err(ApiError::bad("No puedes ofertar en tu propia publicación")); }
    if !(1..=100_000_000).contains(&r.amount_centavos) { return Err(ApiError::bad("Monto inválido")); }
    let message = crate::text(&r.message, 0, 300, "mensaje")?;
    no_contact(&message)?;
    if let Some(p) = &r.meeting_point_id { if !crate::meet::exists(p) { return Err(ApiError::bad("Punto de encuentro desconocido")); } }
    let oid = util::id("off");
    sqlx::query("INSERT INTO offers (id,listing_id,seller_id,buyer_id,amount_centavos,message,status,meeting_point_id,created_at) VALUES ($1,$2,$3,$4,$5,$6,'OPEN',$7,$8)")
        .bind(&oid).bind(id).bind(l.account_id).bind(account).bind(r.amount_centavos).bind(message).bind(r.meeting_point_id).bind(util::now()).execute(&app.db).await?;
    Ok(Json(sqlx::query_as(offer!("WHERE o.id=$1")).bind(oid).fetch_one(&app.db).await?))
}
#[utoipa::path(get, path = "/offers", tag = "marketplace", security(("bearer" = [])), responses((status = 200, body = Vec<Offer>)))]
pub async fn offers(State(app): State<App>, Session(account): Session) -> ApiResult<Json<Vec<Offer>>> {
    Ok(Json(sqlx::query_as(offer!("WHERE o.seller_id=$1 OR o.buyer_id=$1 ORDER BY o.created_at DESC LIMIT 100")).bind(account).fetch_all(&app.db).await?))
}
#[derive(Deserialize, ToSchema)]
pub struct OfferAction { /// accept, reject (seller); withdraw (buyer); complete (each side confirms)
    pub action: String }
#[utoipa::path(post, path = "/offers/{id}/action", tag = "marketplace", security(("bearer" = [])), params(("id" = String, Path)), request_body = OfferAction, responses((status = 200, body = Offer), (status = 409, body = ErrorBody)))]
pub async fn act_offer(State(app): State<App>, Session(account): Session, Path(id): Path<String>, Json(r): Json<OfferAction>) -> ApiResult<Json<Offer>> {
    let mut tx = app.db.begin().await?;
    let q = match r.action.as_str() {
        "accept" => sqlx::query("UPDATE offers SET status='ACCEPTED' WHERE id=$1 AND seller_id=$2 AND status='OPEN'"),
        "reject" => sqlx::query("UPDATE offers SET status='REJECTED' WHERE id=$1 AND seller_id=$2 AND status='OPEN'"),
        "withdraw" => sqlx::query("UPDATE offers SET status='WITHDRAWN' WHERE id=$1 AND buyer_id=$2 AND status='OPEN'"),
        "complete" => sqlx::query("UPDATE offers SET buyer_done=buyer_done OR buyer_id=$2, seller_done=seller_done OR seller_id=$2 WHERE id=$1 AND $2 IN (buyer_id,seller_id) AND status='ACCEPTED'"),
        _ => return Err(ApiError::bad("Acción inválida")),
    };
    if q.bind(&id).bind(&account).execute(&mut *tx).await?.rows_affected() == 0 {
        // Same answer whether the offer is missing, foreign or in another state.
        return Err(ApiError::conflict("La oferta no permite esa acción"));
    }
    // Both sides must confirm before it counts for reputation.
    let done: Option<(String,)> = sqlx::query_as("UPDATE offers o SET status='COMPLETED' FROM listings l WHERE l.id=o.listing_id AND o.id=$1 AND o.status='ACCEPTED' AND buyer_done AND seller_done RETURNING l.kind").bind(&id).fetch_optional(&mut *tx).await?;
    let o: Offer = sqlx::query_as(offer!("WHERE o.id=$1")).bind(&id).fetch_one(&mut *tx).await?;
    if let Some((kind,)) = done {
        attest::record(&mut tx, &app.cfg, if kind == "GOODS" { "GOODS_COMPLETED" } else { "SERVICE_COMPLETED" }, &id, &o.seller_id).await?;
    }
    tx.commit().await?;
    Ok(Json(o))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_details_are_caught_in_public_text() {
        for bad in ["llama al 55 1234 5678", "(55) 1234-5678", "55.12.34.56.78", "a@b.mx"] { assert!(no_contact(bad).is_err(), "{bad}"); }
        for ok in ["Bicicleta rodada 26", "Precio 1500, año 2019", "Modelo 123456789"] { assert!(no_contact(ok).is_ok(), "{ok}"); }
    }
    #[test]
    fn photos_lose_their_metadata() {
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut jpg).encode_image(&image::RgbImage::new(8, 8)).unwrap();
        // Insert an APP1/Exif segment right after SOI.
        let secret = b"Exif\0\0GPS 19.4326,-99.1332";
        let mut seg = vec![0xFF, 0xE1];
        seg.extend(((secret.len() + 2) as u16).to_be_bytes());
        seg.extend(secret);
        jpg.splice(2..2, seg);
        let clean = clean_photo(&jpg).unwrap();
        assert!(!clean.windows(3).any(|w| w == b"GPS"));
        assert!(clean_photo(b"<svg onload=alert(1)>").is_none());
    }
}
