//! Cross-origin resource sharing for browser frontends.
//!
//! The API authenticates with `Authorization: Bearer` headers and JSON bodies,
//! both of which trigger CORS preflights in browsers. This module builds a
//! [`CorsLayer`](tower_http::cors::CorsLayer) from the `CORS_ALLOWED_ORIGINS`
//! environment variable (comma-separated, e.g.
//! `http://localhost:5173,http://localhost:3000`), falling back to common
//! local development origins.

use std::time::Duration;

use cot::http::header::{AUTHORIZATION, CONTENT_TYPE};
use cot::http::{HeaderValue, Method};
use tower_http::cors::CorsLayer;

/// Development origins allowed when `CORS_ALLOWED_ORIGINS` is unset.
const DEFAULT_ORIGINS: [&str; 8] = [
    "http://localhost:3000",
    "http://127.0.0.1:3000",
    "http://localhost:5173",
    "http://127.0.0.1:5173",
    "http://localhost:8080",
    "http://127.0.0.1:8080",
    "http://localhost:4200",
    "http://127.0.0.1:4200",
];

fn parse_origins(configured: Option<&str>) -> Vec<HeaderValue> {
    let candidates: Vec<&str> = configured.map_or_else(
        || DEFAULT_ORIGINS.to_vec(),
        |value| value.split(',').map(str::trim).collect(),
    );

    let mut origins = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if candidate.is_empty() {
            continue;
        }
        match candidate.parse::<HeaderValue>() {
            Ok(origin) => origins.push(origin),
            Err(_) => eprintln!("Ignoring invalid CORS origin: {candidate}"),
        }
    }
    origins
}

fn allowed_origins() -> Vec<HeaderValue> {
    parse_origins(std::env::var("CORS_ALLOWED_ORIGINS").ok().as_deref())
}

/// Build the CORS layer applied to normal and error responses alike.
pub fn cors_layer() -> CorsLayer {
    cors_layer_with(allowed_origins())
}

/// Build the CORS layer for an explicit origin list.
///
/// Kept separate so tests do not depend on the process environment.
pub fn cors_layer_with(origins: Vec<HeaderValue>) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .max_age(Duration::from_hours(1))
}

#[cfg(test)]
mod tests {
    use super::parse_origins;

    #[test]
    fn defaults_cover_common_localhost_ports() {
        let origins: Vec<String> = parse_origins(None)
            .iter()
            .map(|origin| origin.to_str().unwrap_or_default().to_owned())
            .collect();
        assert!(origins.contains(&"http://localhost:5173".to_owned()));
        assert!(origins.contains(&"http://127.0.0.1:3000".to_owned()));
    }

    #[test]
    fn configured_origins_override_defaults() {
        let origins = parse_origins(Some("https://app.example.cl,,http://bad\norigin"));
        assert_eq!(origins.len(), 1);
        assert_eq!(
            origins.first().and_then(|origin| origin.to_str().ok()),
            Some("https://app.example.cl")
        );
    }
}
