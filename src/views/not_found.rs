use std::sync::OnceLock;

use axum::{
    http::{StatusCode, Uri},
    response::{Html, IntoResponse, Response},
    Json,
};

/// The same file as `server.middlewares.static.fallback` in the config.
const PAGE_PATH: &str = "assets/views/404.html";

fn page() -> &'static str {
    static PAGE: OnceLock<String> = OnceLock::new();
    PAGE.get_or_init(|| {
        std::fs::read_to_string(PAGE_PATH).unwrap_or_else(|err| {
            tracing::error!(error = %err, path = PAGE_PATH, "could not read the 404 page");
            "<!doctype html><title>Page not found</title><h1>Page not found</h1>".to_string()
        })
    })
}

/// The 404 page, with status 404.
pub fn page_response() -> Response {
    (StatusCode::NOT_FOUND, Html(page())).into_response()
}

/// The answer for a URL no route matches: Loco's JSON error under `/api`,
/// the 404 page for everything else. Always status 404.
pub async fn fallback(uri: Uri) -> Response {
    if uri.path().starts_with("/api/") {
        let body = serde_json::json!({
            "error": "not_found",
            "description": "Resource was not found",
        });
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    }
    page_response()
}
