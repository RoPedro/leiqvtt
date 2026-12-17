use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use leiqvtt_server::{AppState, router, storage};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

async fn get(path: &str) -> Result<(StatusCode, serde_json::Value), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let app = router(AppState::new(storage::open_in_memory().await?, dir.path())?);
    let response = app
        .oneshot(Request::builder().uri(path).body(Body::empty())?)
        .await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    Ok((status, serde_json::from_slice(&bytes)?))
}

#[tokio::test]
async fn health_reports_ok() -> TestResult {
    let (status, body) = get("/api/v1/health").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["protocol_version"], 1);
    assert!(
        body["sqlite_version"]
            .as_str()
            .is_some_and(|v| v.starts_with('3'))
    );
    Ok(())
}

#[tokio::test]
async fn unknown_api_paths_return_json_404() -> TestResult {
    for path in ["/api/v1/nope", "/api/v2/health", "/api"] {
        let (status, body) = get(path).await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(body["error"]["code"], "not_found", "{path}");
    }
    Ok(())
}
