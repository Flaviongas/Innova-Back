//! Temuco macrosectores: static polygons served raw and structured, plus
//! point-in-polygon lookup.

use std::sync::{Arc, OnceLock};

use cot::Body;
use cot::json::Json;
use cot::request::extractors::UrlQuery;
use cot::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::emergencies::{validate_latitude, validate_longitude};

/// The vendored dataset (`public/data/README.md` for source and license).
const RAW_GEOJSON: &str = include_str!("../public/data/macrosectores.geojson");

/// One parsed macrosector polygon set.
#[derive(Debug, Clone)]
pub struct Macrosector {
    pub id: String,
    pub name: String,
    pub area_km2: f64,
    pub num_uveci: i64,
    pub pob_total: i64,
    /// Outer ring first, holes after; positions are `[longitude, latitude]`.
    /// One polygon per feature, matching the source dataset.
    pub rings: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Deserialize)]
struct RawCollection {
    features: Vec<RawFeature>,
}

#[derive(Debug, Deserialize)]
struct RawFeature {
    #[serde(default)]
    properties: Option<RawProperties>,
    geometry: RawGeometry,
}

#[derive(Debug, Deserialize)]
struct RawProperties {
    #[serde(default)]
    macrosect: Option<String>,
    #[serde(default)]
    area_km2: Option<f64>,
    #[serde(default)]
    num_uveci: Option<i64>,
    #[serde(default)]
    pob_total: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct RawGeometry {
    #[serde(rename = "type")]
    kind: String,
    coordinates: Vec<Vec<Vec<f64>>>,
}

/// URL- and id-safe identifier derived from the official name.
fn slugify(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter_map(|character| match character {
            'a'..='z' | '0'..='9' => Some(character),
            ' ' | '-' | '_' => Some('-'),
            'á' => Some('a'),
            'é' => Some('e'),
            'í' => Some('i'),
            'ó' => Some('o'),
            'ú' | 'ü' => Some('u'),
            'ñ' => Some('n'),
            _ => None,
        })
        .collect()
}

fn parse_collection(raw: &str) -> Result<Vec<Macrosector>, String> {
    let collection: RawCollection =
        serde_json::from_str(raw).map_err(|error| format!("invalid macrosectores GeoJSON: {error}"))?;
    if collection.features.is_empty() {
        return Err("macrosectores GeoJSON contains no features".to_owned());
    }

    let mut sectors = Vec::with_capacity(collection.features.len());
    for (index, feature) in collection.features.iter().enumerate() {
        let properties = feature.properties.as_ref().ok_or_else(|| {
            format!("macrosector feature {index} has no properties")
        })?;
        let name = properties.macrosect.as_deref().ok_or_else(|| {
            format!("macrosector feature {index} has no name")
        })?;
        if feature.geometry.kind != "Polygon" {
            return Err(format!(
                "macrosector {name} is not a Polygon: {}",
                feature.geometry.kind
            ));
        }
        let mut rings = Vec::with_capacity(feature.geometry.coordinates.len());
        for ring in &feature.geometry.coordinates {
            let mut parsed: Vec<[f64; 2]> = Vec::with_capacity(ring.len());
            for position in ring {
                match position.as_slice() {
                    [longitude, latitude, ..] => parsed.push([*longitude, *latitude]),
                    _ => {
                        return Err(format!(
                            "macrosector {name} has a malformed position"
                        ));
                    }
                }
            }
            if parsed.is_empty() {
                return Err(format!("macrosector {name} has an empty ring"));
            }
            rings.push(parsed);
        }
        if rings.is_empty() {
            return Err(format!("macrosector {name} has no rings"));
        }
        sectors.push(Macrosector {
            id: slugify(name),
            name: name.to_owned(),
            area_km2: properties.area_km2.unwrap_or(0.0),
            num_uveci: properties.num_uveci.unwrap_or(0),
            pob_total: properties.pob_total.unwrap_or(0),
            rings,
        });
    }
    Ok(sectors)
}

static SECTORS: OnceLock<Arc<Vec<Macrosector>>> = OnceLock::new();

fn load() -> cot::Result<Arc<Vec<Macrosector>>> {
    if let Some(sectors) = SECTORS.get() {
        return Ok(Arc::clone(sectors));
    }
    match parse_collection(RAW_GEOJSON) {
        Ok(sectors) => Ok(Arc::clone(SECTORS.get_or_init(|| Arc::new(sectors)))),
        Err(message) => Err(cot::Error::internal(message)),
    }
}

/// Parse and cache the dataset, failing fast on corrupt data.
///
/// Called from `App::init` so a bad bundle stops boot instead of requests.
pub fn ensure_loaded() -> cot::Result<()> {
    load().map(|_| ())
}

/// Shared read-only access to the parsed sector catalog.
pub fn all_sectors() -> cot::Result<Arc<Vec<Macrosector>>> {
    load()
}

/// Derive the containing sector id for coordinates, if any.
///
/// Shared by the public lookup and emergency writes so both use the exact
/// same geometry.
pub fn locate_id(longitude: f64, latitude: f64) -> cot::Result<Option<String>> {
    let sectors = load()?;
    Ok(locate(&sectors, longitude, latitude).map(|sector| sector.id.clone()))
}

/// Even-odd ray casting: inside the outer ring and in none of the holes.
// Arithmetic on bounded WGS84 inputs cannot overflow to a panic; the
// `allow` documents the intentional exception (see design.md).
#[allow(clippy::arithmetic_side_effects)]
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn ring_contains(ring: &[[f64; 2]], longitude: f64, latitude: f64) -> bool {
    let Some(last) = ring.last() else {
        return false;
    };
    let mut previous = *last;
    let mut inside = false;
    for point in ring {
        let [xi, yi] = *point;
        let [xj, yj] = previous;
        if (yi > latitude) != (yj > latitude) {
            let intersect = (xj - xi) * (latitude - yi) / (yj - yi) + xi;
            if longitude < intersect {
                inside = !inside;
            }
        }
        previous = [xi, yi];
    }
    inside
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn polygon_contains(polygon: &[Vec<[f64; 2]>], longitude: f64, latitude: f64) -> bool {
    let Some(outer) = polygon.first() else {
        return false;
    };
    ring_contains(outer, longitude, latitude)
        && polygon
            .iter()
            .skip(1)
            .all(|hole| !ring_contains(hole, longitude, latitude))
}

/// First sector containing the point, in dataset order.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn locate(sectors: &[Macrosector], longitude: f64, latitude: f64) -> Option<&Macrosector> {
    sectors
        .iter()
        .find(|sector| polygon_contains(&sector.rings, longitude, latitude))
}

/// Public summary of a macrosector.
#[derive(Debug, Clone, Serialize)]
pub struct MacrosectorView {
    pub id: String,
    pub name: String,
    pub area_km2: f64,
    pub num_uveci: i64,
    pub pob_total: i64,
}

#[derive(Debug, Serialize)]
pub struct MacrosectorListResponse {
    pub macrosectores: Vec<MacrosectorView>,
}

#[derive(Debug, Serialize)]
pub struct LocateResponse {
    pub macrosector: Option<MacrosectorView>,
}

#[derive(Debug, Deserialize)]
pub struct LocateQuery {
    pub lat: f64,
    pub lng: f64,
}

fn view_of(sector: &Macrosector) -> MacrosectorView {
    MacrosectorView {
        id: sector.id.clone(),
        name: sector.name.clone(),
        area_km2: sector.area_km2,
        num_uveci: sector.num_uveci,
        pob_total: sector.pob_total,
    }
}

/// Serve the vendored file byte-for-byte.
pub async fn raw_geojson() -> cot::Result<Response> {
    Body::from(RAW_GEOJSON)
        .with_content_type("application/geo+json")
        .into_response()
}

pub async fn list_macrosectores() -> cot::Result<Response> {
    let sectors = load()?;
    let macrosectores = sectors.iter().map(view_of).collect::<Vec<_>>();
    Json(MacrosectorListResponse { macrosectores }).into_response()
}

pub async fn locate_macrosector(
    UrlQuery(query): UrlQuery<LocateQuery>,
) -> cot::Result<Response> {
    if let Err(message) = validate_latitude(query.lat) {
        return ApiError::bad_request(message).into_response();
    }
    if let Err(message) = validate_longitude(query.lng) {
        return ApiError::bad_request(message).into_response();
    }

    let sectors = load()?;
    let macrosector = locate(&sectors, query.lng, query.lat).map(view_of);
    Json(LocateResponse { macrosector }).into_response()
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)] // assertions are the point of tests
mod tests {
    use super::{load, locate, parse_collection, slugify};

    #[test]
    fn bundled_file_parses() -> cot::Result<()> {
        let sectors = load().map_err(cot::Error::internal)?;
        assert_eq!(sectors.len(), 10);
        let names: Vec<&str> = sectors.iter().map(|sector| sector.name.as_str()).collect();
        assert!(names.contains(&"CENTRO"));
        assert!(names.contains(&"ÑIELOL"));
        assert!(sectors.iter().all(|sector| !sector.rings.is_empty()));
        Ok(())
    }

    #[test]
    fn slugs_are_stable() {
        assert_eq!(super::slugify("COSTANERA DEL CAUTIN"), "costanera-del-cautin");
        assert_eq!(super::slugify("ÑIELOL"), "nielol");
        assert_eq!(slugify("PEDRO DE VALDIVIA"), "pedro-de-valdivia");
    }

    #[test]
    fn known_points_resolve() -> cot::Result<()> {
        let sectors = load().map_err(cot::Error::internal)?;
        // Plaza de Armas, Temuco.
        let centro = locate(&sectors, -72.5901, -38.7397)
            .ok_or_else(|| cot::Error::internal("plaza must resolve"))?;
        assert_eq!(centro.name, "CENTRO");
        // Labranza centroid, verified against the polygons.
        let labranza = locate(&sectors, -72.7649, -38.7603)
            .ok_or_else(|| cot::Error::internal("labranza must resolve"))?;
        assert_eq!(labranza.name, "LABRANZA");
        Ok(())
    }

    #[test]
    fn outside_points_resolve_to_none() -> cot::Result<()> {
        let sectors = load().map_err(cot::Error::internal)?;
        // Pacific Ocean, west of Temuco.
        assert!(locate(&sectors, -73.0, -38.70).is_none());
        // Far away.
        assert!(locate(&sectors, 0.0, 0.0).is_none());
        // Near-city gap east of the commune.
        assert!(locate(&sectors, -72.55, -38.75).is_none());
        Ok(())
    }

    #[test]
    fn corrupt_inputs_fail() {
        assert!(parse_collection("").is_err());
        assert!(parse_collection("{bad").is_err());
        assert!(parse_collection(r#"{"type":"FeatureCollection","features":[]}"#).is_err());
        assert!(parse_collection(
            r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[0.0,0.0]}}]}"#
        )
        .is_err());
    }
}
