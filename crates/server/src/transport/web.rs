//! Serves the web client (`web/apps/vtt/dist`), embedded at build time with the
//! `embed-web` feature. Unknown paths fall back to `index.html` (single-page app).

use axum::http::Uri;
use axum::response::{IntoResponse, Response};

use super::api;

pub async fn serve(uri: Uri) -> Response {
    // Unknown API paths (including other versions like /api/v2) get a JSON 404,
    // never the HTML app.
    if uri.path() == "/api" || uri.path().starts_with("/api/") {
        return api::not_found().await.into_response();
    }
    embedded::serve(uri.path())
}

#[cfg(feature = "embed-web")]
mod embedded {
    use axum::http::{HeaderValue, StatusCode, header};
    use axum::response::{IntoResponse, Response};
    use rust_embed::Embed;

    #[derive(Embed)]
    #[folder = "../../web/apps/vtt/dist"]
    struct WebAssets;

    pub fn serve(path: &str) -> Response {
        let path = path.trim_start_matches('/');
        if let Some(file) = WebAssets::get(path) {
            return file_response(path, file.data.into_owned());
        }
        // Missing files with an extension are real 404s; anything else is an app route.
        let is_file_request = path
            .rsplit('/')
            .next()
            .is_some_and(|last| last.contains('.'));
        match WebAssets::get("index.html") {
            Some(index) if !is_file_request => file_response("index.html", index.data.into_owned()),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    }

    fn file_response(path: &str, body: Vec<u8>) -> Response {
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        // Vite puts content-hashed files under assets/: cache them forever.
        let cache = if path.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        let mut response = body.into_response();
        let headers = response.headers_mut();
        if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
            headers.insert(header::CONTENT_TYPE, value);
        }
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        response
    }
}

#[cfg(not(feature = "embed-web"))]
mod embedded {
    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};

    pub fn serve(_path: &str) -> Response {
        (
            StatusCode::NOT_FOUND,
            "This build does not embed the web client.\n\
             In development, open the Vite dev server instead: http://localhost:7355 (`just dev`).\n\
             For a release build with the client embedded: `just build`.\n",
        )
            .into_response()
    }
}
