//! `/metrics`: the request metrics of the app's routes, rendered on the metrics router.
//! A test binary of its own: the recorder is global to the process.

use std::collections::HashMap;

use anyhow::Result;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use notes_stats::{AppState, config::Config, metrics, notes_api::NotesApi, routes};
use tower::ServiceExt;

#[tokio::test]
async fn requests_are_counted_by_route_template() -> Result<()> {
    let handle = metrics::install()?;
    let map: HashMap<String, String> = [
        ("NOTES_API_URL", "http://notes-api.invalid"),
        ("NOTES_API_TOKEN_FILE", "/nonexistent"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let config = Config::from_lookup(|k| map.get(k).cloned())?;
    let notes_api = NotesApi::new(
        &config.notes_api_url,
        config.notes_api_token_file.clone(),
        config.upstream_timeout,
    )?;
    let app = routes::router(AppState::new(config, notes_api));

    for uri in ["/healthz", "/healthz", "/readyz", "/no-such-route"] {
        app.clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty())?)
            .await?;
    }

    let res = metrics::router(handle)
        .oneshot(Request::builder().uri("/metrics").body(Body::empty())?)
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let body = String::from_utf8(res.into_body().collect().await?.to_bytes().to_vec())?;
    assert!(
        body.contains(r#"http_requests_total{method="GET",route="/healthz",status="200"} 2"#),
        "{body}"
    );
    assert!(body.contains(r#"route="/readyz""#), "{body}");
    assert!(
        body.contains("http_request_duration_seconds_bucket"),
        "{body}"
    );
    // Unmatched paths are not counted: no unbounded label values.
    assert!(!body.contains("no-such-route"), "{body}");
    Ok(())
}
