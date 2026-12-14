//! Reviewed public meeting points. Distances are straight-line and labelled so.
use crate::error::*;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Point { pub id: String, pub name: String, pub category: String, pub area: String, pub lat: f64, pub lon: f64, pub wheelchair: Option<bool>, pub hours: Option<String> }

static POINTS: LazyLock<Vec<Point>> = LazyLock::new(|| {
    let g: serde_json::Value = serde_json::from_str(include_str!("../../../data/meeting-points.geojson")).expect("bundled catalog is valid");
    g["features"].as_array().into_iter().flatten().filter_map(|f| {
        let (p, c) = (&f["properties"], &f["geometry"]["coordinates"]);
        let s = |k: &str| p[k].as_str().map(str::to_owned);
        Some(Point { id: s("id")?, name: s("name")?, category: s("category")?, area: s("area")?, lon: c[0].as_f64()?, lat: c[1].as_f64()?, wheelchair: p["wheelchair"].as_bool(), hours: s("hours") })
    }).collect()
});
pub fn exists(id: &str) -> bool { POINTS.iter().any(|p| p.id == id) }

#[utoipa::path(get, path = "/meet/points", tag = "meet", responses((status = 200, body = Vec<Point>)))]
pub async fn points() -> Json<&'static Vec<Point>> { Json(&POINTS) }

#[derive(Deserialize, ToSchema)]
pub struct Zone { pub lat: f64, pub lon: f64 }
#[derive(Deserialize, ToSchema)]
pub struct Suggest { pub a: Zone, pub b: Zone, #[serde(default)] pub wheelchair: bool }
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion { pub point: Point, pub km_a: f64, pub km_b: f64, /// Always "straight_line" in v0.1
    #[schema(value_type = String)] pub distance_kind: &'static str }

/// ~1 km grid: exact coordinates are coarsened before use and never stored.
fn coarse(z: &Zone) -> Zone { Zone { lat: (z.lat * 100.0).round() / 100.0, lon: (z.lon * 100.0).round() / 100.0 } }
fn km(a: &Zone, lat: f64, lon: f64) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), lat.to_radians());
    let h = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * ((lon - a.lon).to_radians() / 2.0).sin().powi(2);
    12742.0 * h.sqrt().asin()
}
fn cost(a: f64, b: f64) -> f64 { 0.5 * a.max(b) + 0.3 * (a + b) + 0.2 * (a - b).abs() }

#[utoipa::path(post, path = "/meet/suggest", tag = "meet", request_body = Suggest, responses((status = 200, body = Vec<Suggestion>), (status = 400, body = ErrorBody)))]
pub async fn suggest(Json(r): Json<Suggest>) -> ApiResult<Json<Vec<Suggestion>>> {
    for z in [&r.a, &r.b] { if !(z.lat.abs() <= 90.0 && z.lon.abs() <= 180.0) { return Err(ApiError::bad("Zona inválida")); } }
    let (a, b) = (coarse(&r.a), coarse(&r.b));
    let mut v: Vec<Suggestion> = POINTS.iter().filter(|p| !r.wheelchair || p.wheelchair == Some(true))
        .map(|p| Suggestion { km_a: km(&a, p.lat, p.lon), km_b: km(&b, p.lat, p.lon), point: p.clone(), distance_kind: "straight_line" }).collect();
    v.sort_by(|x, y| cost(x.km_a, x.km_b).total_cmp(&cost(y.km_a, y.km_b)));
    v.truncate(5);
    Ok(Json(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_loads_and_distance_is_sane() {
        assert!(!POINTS.is_empty());
        // Zocalo to Angel de la Independencia is about 3.7 km.
        let d = km(&Zone { lat: 19.4326, lon: -99.1332 }, 19.4270, -99.1677);
        assert!((3.5..3.9).contains(&d), "{d}");
    }
    #[test]
    fn prefers_fair_trips() { assert!(cost(3.0, 3.0) < cost(0.0, 6.0)); }
}
