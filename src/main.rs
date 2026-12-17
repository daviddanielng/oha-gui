use axum::{
    Json, Router,
    http::{
        HeaderMap, StatusCode,
        header::{CONTENT_TYPE, HOST},
    },
    response::{Html, IntoResponse},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::{process::Command, sync::Semaphore};

const ADDR: &str = "127.0.0.1:56603";

#[derive(Deserialize)]
struct Run {
    url: String,
    method: String,
    headers: String,
    body: String,
    requests: u32,
    concurrency: u32,
    rate: u32,
}

// Blocks DNS rebinding: only accept requests addressed to this machine.
fn local(h: &HeaderMap) -> bool {
    matches!(
        h.get(HOST).and_then(|v| v.to_str().ok()),
        Some("localhost:56603" | "127.0.0.1:56603")
    )
}

async fn index(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    Html(include_str!("index.html")).into_response()
}

async fn favicon(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(CONTENT_TYPE, "image/svg+xml")],
        include_str!("assets/oha-icon.svg"),
    )
        .into_response()
}

async fn health(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (StatusCode::OK, "oha-gui").into_response()
}

async fn oha(r: Run) -> Result<Value, String> {
    if !(r.url.starts_with("http://") || r.url.starts_with("https://")) {
        return Err("URL must start with http:// or https://".into());
    }
    let mut cmd = Command::new("oha");
    cmd.args(["--no-tui", "--output-format", "json", "-t", "10s"])
        .args(["-n", &r.requests.clamp(1, 10_000).to_string()])
        .args(["-c", &r.concurrency.clamp(1, 100).to_string()])
        .args(["-q", &r.rate.clamp(1, 500).to_string()])
        .args(["-m", &r.method]);
    for line in r.headers.lines().filter(|l| !l.trim().is_empty()) {
        cmd.args(["-H", line.trim()]);
    }
    if !r.body.is_empty() {
        cmd.args(["-d", &r.body]);
    }
    cmd.arg("--").arg(&r.url).kill_on_drop(true);

    let out = tokio::time::timeout(Duration::from_secs(300), cmd.output())
        .await
        .map_err(|_| "Test took over 5 minutes and was stopped".to_string())?
        .map_err(|e| format!("Could not start oha: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Bad output from oha: {e}"))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // One test at a time, so runs don't skew each other.
    let gate = Arc::new(Semaphore::new(1));
    let app = Router::new()
        .route("/", get(index))
        .route("/favicon.svg", get(favicon))
        .route("/healthz", get(health))
        .route(
            "/run",
            post(move |h: HeaderMap, Json(r): Json<Run>| async move {
                if !local(&h) {
                    return (StatusCode::FORBIDDEN, "Forbidden".to_string()).into_response();
                }
                let Ok(_permit) = gate.try_acquire() else {
                    return (
                        StatusCode::CONFLICT,
                        "A test is already running".to_string(),
                    )
                        .into_response();
                };
                match oha(r).await {
                    Ok(v) => Json(v).into_response(),
                    Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind(ADDR).await?;
    println!("Open http://{ADDR}");
    axum::serve(listener, app).await
}
