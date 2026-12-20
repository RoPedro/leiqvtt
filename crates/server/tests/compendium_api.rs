//! The compendium upload and import API, end to end through the router.

mod common;

use std::io::Write;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Api {
    app: Router,
    _dir: tempfile::TempDir,
}

impl Api {
    async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let (app, _db, token) = common::app_with_admin(dir.path()).await?;
        Ok(Self {
            app: common::as_admin(app, &token),
            _dir: dir,
        })
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Body,
        json: bool,
    ) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
        let mut request = Request::builder().method(method).uri(path);
        if json {
            request = request.header("content-type", "application/json");
        }
        let response = self.app.clone().oneshot(request.body(body)?).await?;
        let status = response.status();
        let bytes = response.into_body().collect().await?.to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok((status, value))
    }

    async fn json(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
        self.call(method, path, Body::from(body.to_string()), true)
            .await
    }

    async fn get(&self, path: &str) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
        self.call(Method::GET, path, Body::empty(), false).await
    }

    async fn chunk(
        &self,
        id: &str,
        offset: usize,
        bytes: &[u8],
    ) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
        self.call(
            Method::PUT,
            &format!("/api/v1/compendium/uploads/{id}?offset={offset}"),
            Body::from(bytes.to_vec()),
            false,
        )
        .await
    }

    /// Creates an upload and sends `zip` in two chunks.
    async fn upload(&self, zip: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
        let (status, upload) = self
            .json(
                Method::POST,
                "/api/v1/compendium/uploads",
                json!({"file_name": "5etools.zip", "size_bytes": zip.len()}),
            )
            .await?;
        assert_eq!(status, StatusCode::CREATED, "{upload}");
        let id = upload["upload_id"].as_str().ok_or("no id")?.to_owned();
        let half = zip.len() / 2;
        assert_eq!(self.chunk(&id, 0, &zip[..half]).await?.0, StatusCode::OK);
        assert_eq!(self.chunk(&id, half, &zip[half..]).await?.0, StatusCode::OK);
        Ok(id)
    }

    /// Polls a job until it finishes.
    async fn wait(&self, job_id: &str) -> Result<Value, Box<dyn std::error::Error>> {
        for _ in 0..200 {
            let (_, job) = self
                .get(&format!("/api/v1/compendium/imports/{job_id}"))
                .await?;
            if job["state"] == "done" || job["state"] == "failed" {
                return Ok(job);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Err("import did not finish".into())
    }
}

/// A ZIP with a tiny 5etools folder inside `my-5etools/data/`.
fn sample_zip(with_books: bool) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let mut files = vec![
        ("bestiary/index.json", r#"{"TST": "bestiary-tst.json"}"#),
        (
            "bestiary/bestiary-tst.json",
            r#"{"monster": [{"name": "Test Brute", "source": "TST", "cr": "1"}]}"#,
        ),
        ("spells/index.json", r#"{"HB": "spells-hb.json"}"#),
        (
            "spells/spells-hb.json",
            r#"{"spell": [{"name": "Test Bolt", "source": "HB", "level": 1}]}"#,
        ),
    ];
    if with_books {
        // Content beyond monsters and spells, plus files no entry comes from.
        files.push(("class/index.json", r#"{"bard": "class-bard.json"}"#));
        files.push((
            "class/class-bard.json",
            r#"{"class": [{"name": "Bard", "source": "TST"}],
                "classFeature": [{"name": "Jack of All Trades", "source": "TST", "className": "Bard",
                    "classSource": "TST", "level": 2, "entries": ["Half proficiency."]}]}"#,
        ));
        files.push(("fluff-bestiary.json", "{}"));
        files.push(("brand-new-content.json", "{}"));
        files.push((
            "books.json",
            r#"{"book": [{"id": "TST", "source": "TST", "name": "Test Book", "group": "core"}]}"#,
        ));
    }
    for (path, text) in files {
        zip.start_file(format!("my-5etools/data/{path}"), options)?;
        zip.write_all(text.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

#[tokio::test]
async fn upload_in_chunks_then_import() -> TestResult {
    let api = Api::new().await?;
    let zip = sample_zip(true)?;
    let id = api.upload(&zip).await?;

    let (_, status) = api.get(&format!("/api/v1/compendium/uploads/{id}")).await?;
    assert_eq!(status["received_bytes"], zip.len());

    let (status, job) = api
        .json(
            Method::POST,
            &format!("/api/v1/compendium/uploads/{id}/import"),
            json!({"sources": ["tst"]}),
        )
        .await?;
    assert_eq!(status, StatusCode::ACCEPTED, "{job}");
    let job = api.wait(job["job_id"].as_str().ok_or("no job id")?).await?;
    assert_eq!(job["state"], "done", "{job}");
    assert_eq!(
        (
            job["sources_total"].as_u64(),
            job["entries_stored"].as_u64()
        ),
        (Some(1), Some(3)),
        "the monster, the class and its feature"
    );
    assert_eq!(
        (
            job["skipped_files"].as_u64(),
            job["unrecognized_files"].as_u64()
        ),
        (Some(2), Some(1)),
        "the lore file and the unknown one are reported"
    );

    // The upload is gone once the import has it.
    assert_eq!(
        api.get(&format!("/api/v1/compendium/uploads/{id}"))
            .await?
            .0,
        StatusCode::NOT_FOUND
    );

    let (_, list) = api.get("/api/v1/compendium/sources").await?;
    assert_eq!(
        list["sources"],
        json!([{"id": "TST", "name": "Test Book", "group": "core", "entries": 3, "imported_at": list["sources"][0]["imported_at"]}])
    );

    let (status, _) = api
        .call(
            Method::DELETE,
            "/api/v1/compendium/sources/tst",
            Body::empty(),
            false,
        )
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = api
        .call(
            Method::DELETE,
            "/api/v1/compendium/sources/tst",
            Body::empty(),
            false,
        )
        .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("source_not_found"))
    );
    Ok(())
}

#[tokio::test]
async fn import_without_body_imports_everything() -> TestResult {
    let api = Api::new().await?;
    let id = api.upload(&sample_zip(true)?).await?;
    let (status, job) = api
        .call(
            Method::POST,
            &format!("/api/v1/compendium/uploads/{id}/import"),
            Body::empty(),
            false,
        )
        .await?;
    assert_eq!(status, StatusCode::ACCEPTED, "{job}");
    let job = api.wait(job["job_id"].as_str().ok_or("no job id")?).await?;
    assert_eq!(
        (
            job["sources_total"].as_u64(),
            job["entries_stored"].as_u64()
        ),
        (Some(2), Some(4))
    );
    Ok(())
}

#[tokio::test]
async fn chunks_must_follow_each_other() -> TestResult {
    let api = Api::new().await?;
    let (_, upload) = api
        .json(
            Method::POST,
            "/api/v1/compendium/uploads",
            json!({"file_name": "a.zip", "size_bytes": 10}),
        )
        .await?;
    let id = upload["upload_id"].as_str().ok_or("no id")?;

    let (status, body) = api.chunk(id, 4, b"abcd").await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("upload_offset_mismatch"))
    );
    assert_eq!(api.chunk(id, 0, b"abcd").await?.0, StatusCode::OK);
    let (status, body) = api.chunk(id, 4, b"too many bytes").await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("chunk_past_end"))
    );

    let too_big = vec![0u8; 8 * 1024 * 1024 + 1];
    let (status, body) = api.chunk(id, 4, &too_big).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::PAYLOAD_TOO_LARGE, Some("chunk_too_large"))
    );

    // Importing before the upload is complete is refused.
    let (status, body) = api
        .call(
            Method::POST,
            &format!("/api/v1/compendium/uploads/{id}/import"),
            Body::empty(),
            false,
        )
        .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("upload_incomplete"))
    );

    let (status, _) = api
        .call(
            Method::DELETE,
            &format!("/api/v1/compendium/uploads/{id}"),
            Body::empty(),
            false,
        )
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        api.get(&format!("/api/v1/compendium/uploads/{id}"))
            .await?
            .0,
        StatusCode::NOT_FOUND
    );
    Ok(())
}

#[tokio::test]
async fn refuses_bad_files() -> TestResult {
    let api = Api::new().await?;
    for (body, code) in [
        (
            json!({"file_name": "data.tar", "size_bytes": 10}),
            "invalid_file_name",
        ),
        (
            json!({"file_name": "huge.zip", "size_bytes": 1u64 << 40}),
            "upload_too_large",
        ),
        (json!({"file_name": "a.zip"}), "invalid_request"),
    ] {
        let (_, response) = api
            .json(Method::POST, "/api/v1/compendium/uploads", body)
            .await?;
        assert_eq!(response["error"]["code"], code);
    }

    // A ZIP without books.json, and a file that isn't a ZIP, fail when the import starts.
    for (bytes, code) in [
        (sample_zip(false)?, "not_5etools"),
        (b"definitely not a zip".to_vec(), "invalid_zip"),
    ] {
        let id = api.upload(&bytes).await?;
        let (status, body) = api
            .call(
                Method::POST,
                &format!("/api/v1/compendium/uploads/{id}/import"),
                Body::empty(),
                false,
            )
            .await?;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some(code))
        );
        api.call(
            Method::DELETE,
            &format!("/api/v1/compendium/uploads/{id}"),
            Body::empty(),
            false,
        )
        .await?;
    }
    Ok(())
}
