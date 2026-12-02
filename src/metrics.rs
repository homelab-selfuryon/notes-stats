//! Prometheus metrics. With `metrics: true` in `deploy/deploy.cue` the platform sets
//! `METRICS_PORT`; `/metrics` is served there only, on a listener of its own that the
//! network policy opens to VictoriaMetrics alone. The app port never serves it, so it is not
//! reachable through the Service or the Gateway.
//!
//! Record the app's own metrics with the `metrics` macros (`metrics::counter!`, `gauge!`,
//! `histogram!`); without `METRICS_PORT` no recorder is installed and they cost nothing.

use std::time::Instant;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::{MatchedPath, Request},
    middleware::Next,
    response::Response,
    routing::get,
};
use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};

/// Latency buckets of `http_request_duration_seconds`, in seconds.
const BUCKETS: &[f64] = &[
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// Installs the global recorder and returns the handle `/metrics` renders.
pub fn install() -> Result<PrometheusHandle> {
    builder()?
        .install_recorder()
        .context("installing the metrics recorder")
}

/// The recorder settings, shared with the tests.
pub fn builder() -> Result<PrometheusBuilder> {
    PrometheusBuilder::new()
        .set_buckets_for_metric(
            Matcher::Full("http_request_duration_seconds".to_owned()),
            BUCKETS,
        )
        .context("setting histogram buckets")
}

/// The router of the metrics listener: `/metrics` only.
pub fn router(handle: PrometheusHandle) -> Router {
    Router::new().route("/metrics", get(move || std::future::ready(handle.render())))
}

/// Middleware for the app's routes: `http_requests_total` and
/// `http_request_duration_seconds` by method, route template and status. Added with
/// `route_layer`, so unmatched paths (404) are not counted and cannot grow the label set.
pub async fn track(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(String::new, |p| p.as_str().to_owned());
    let method = req.method().to_string();
    let res = next.run(req).await;
    let labels = [
        ("method", method),
        ("route", route),
        ("status", res.status().as_u16().to_string()),
    ];
    metrics::counter!("http_requests_total", &labels).increment(1);
    metrics::histogram!("http_request_duration_seconds", &labels)
        .record(start.elapsed().as_secs_f64());
    res
}
