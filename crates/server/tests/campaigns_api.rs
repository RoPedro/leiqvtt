//! `/api/v1/campaigns` end to end through the router.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use leiqvtt_server::{AppState, router, storage};
use serde_json::{Value, json};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

async fn app() -> Result<(Router, tempfile::TempDir), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let app = router(AppState::new(storage::open_in_memory().await?, dir.path())?);
    Ok((app, dir))
}

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
    let mut request = Request::builder().method(method).uri(path);
    let body = match body {
        Some(json) => {
            request = request.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app.clone().oneshot(request.body(body)?).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((status, value))
}

#[tokio::test]
async fn create_read_update_delete() -> TestResult {
    let (app, _dir) = app().await?;
    let (status, list) = call(&app, Method::GET, "/api/v1/campaigns", None).await?;
    assert_eq!((status, list), (StatusCode::OK, json!({"campaigns": []})));

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        Some(json!({"name": "  Curse of Strahd  "})),
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["name"], "Curse of Strahd");
    assert_eq!(created["description"], "");
    assert_eq!(
        (
            created["rules_edition"].as_str(),
            created["distance_unit"].as_str()
        ),
        (Some("2014"), Some("feet"))
    );
    let id = created["id"].as_str().ok_or("no id")?.to_owned();

    let (_, second) = call(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        Some(json!({"name": "Mansion", "description": "One-shot", "rules_edition": "2024", "distance_unit": "meters"})),
    )
    .await?;
    let (_, list) = call(&app, Method::GET, "/api/v1/campaigns", None).await?;
    let names: Vec<&str> = list["campaigns"]
        .as_array()
        .ok_or("no list")?
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    assert_eq!(names, ["Mansion", "Curse of Strahd"]); // newest first
    assert_eq!(second["rules_edition"], "2024");

    let (status, updated) = call(
        &app,
        Method::PATCH,
        &format!("/api/v1/campaigns/{id}"),
        Some(json!({"description": "Barovia", "rules_edition": "2024"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(
        (updated["name"].as_str(), updated["description"].as_str()),
        (Some("Curse of Strahd"), Some("Barovia"))
    );
    assert_eq!(updated["rules_edition"], "2024");
    assert_eq!(updated["created_at"], created["created_at"]);

    let (_, read) = call(&app, Method::GET, &format!("/api/v1/campaigns/{id}"), None).await?;
    assert_eq!(read, updated);

    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/v1/campaigns/{id}"),
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for method in [Method::GET, Method::DELETE] {
        let (status, body) = call(&app, method, &format!("/api/v1/campaigns/{id}"), None).await?;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (StatusCode::NOT_FOUND, Some("campaign_not_found"))
        );
    }
    let (status, body) = call(
        &app,
        Method::PATCH,
        "/api/v1/campaigns/nope",
        Some(json!({"name": "x"})),
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("campaign_not_found"))
    );
    Ok(())
}

#[tokio::test]
async fn refuses_invalid_input() -> TestResult {
    let (app, _dir) = app().await?;
    for (body, code) in [
        (json!({"name": "   "}), "campaign_name_required"),
        (json!({"name": "x".repeat(81)}), "campaign_name_too_long"),
        (
            json!({"name": "ok", "description": "x".repeat(501)}),
            "campaign_description_too_long",
        ),
        (
            json!({"name": "ok", "rules_edition": "2030"}),
            "invalid_request",
        ),
        (json!({"description": "no name"}), "invalid_request"),
    ] {
        let (_, response) = call(&app, Method::POST, "/api/v1/campaigns", Some(body)).await?;
        assert_eq!(response["error"]["code"], code);
    }
    // Limits count characters, not bytes: 80 accented letters fit.
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        Some(json!({"name": "é".repeat(80)})),
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED);
    Ok(())
}

#[tokio::test]
async fn rolls_dice_for_a_campaign() -> TestResult {
    let (app, _dir) = app().await?;
    let (_, game) = call(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        Some(json!({"name": "A"})),
    )
    .await?;
    let id = game["id"].as_str().ok_or("no id")?;
    let path = format!("/api/v1/campaigns/{id}/rolls");

    let (status, roll) = call(
        &app,
        Method::POST,
        &path,
        Some(json!({"count": 5, "sides": 6, "modifier": 2, "visibility": "gm"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{roll}");
    let dice: Vec<i64> = roll["dice"]
        .as_array()
        .ok_or("no dice")?
        .iter()
        .filter_map(Value::as_i64)
        .collect();
    assert_eq!(dice.len(), 5);
    assert!(dice.iter().all(|d| (1..=6).contains(d)));
    assert_eq!(roll["total"], dice.iter().sum::<i64>() + 5 * 2);
    assert_eq!(
        (roll["visibility"].clone(), roll["campaign_id"].clone()),
        (json!("gm"), json!(id))
    );

    // Defaults: no modifier, public.
    let (_, roll) = call(
        &app,
        Method::POST,
        &path,
        Some(json!({"count": 1, "sides": 20})),
    )
    .await?;
    assert_eq!(
        (roll["modifier"].clone(), roll["visibility"].clone()),
        (json!(0), json!("public"))
    );

    let (status, error) = call(
        &app,
        Method::POST,
        &path,
        Some(json!({"count": 0, "sides": 6})),
    )
    .await?;
    assert_eq!(
        (status, error["error"]["code"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("roll_count_invalid")
        )
    );
    let (status, error) = call(
        &app,
        Method::POST,
        "/api/v1/campaigns/missing/rolls",
        Some(json!({"count": 1, "sides": 6})),
    )
    .await?;
    assert_eq!(
        (status, error["error"]["code"].clone()),
        (StatusCode::NOT_FOUND, json!("campaign_not_found"))
    );

    // Outside a game.
    let (status, roll) = call(
        &app,
        Method::POST,
        "/api/v1/rolls",
        Some(json!({"count": 2, "sides": 8})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{roll}");
    assert!(roll.get("campaign_id").is_none());
    Ok(())
}
