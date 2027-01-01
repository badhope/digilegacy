//! DigiLegacy Platform API — M2 read surface.
//!
//! M1's encrypted Store is now wired in; overview/assets/plan/security/runs
//! are served from real rows. Writes stay behind the HTTP token gate until the
//! auth flow lands. The Web console can switch to live reads without a second
//! backend.

mod generated;
mod local_models;

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Json, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, patch, post, put},
    Router,
};
use digilegacy_application::{jobs, Application};
use digilegacy_domains::{approvals, assets, audit, discovery, notify, plan, policy};
use digilegacy_foundation::{Envelope, Permission, PlatformError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::info;

#[derive(Clone)]
pub struct AppState {
    pub app: Arc<Application>,
    pub write_token: Option<String>,
    pub metrics: Arc<Metrics>,
    pub web_dir: Option<PathBuf>,
    pub allowed_hosts: Vec<String>,
}

const LATENCY_BOUNDS_MS: [u64; 12] = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 30000];

/// Process-local HTTP counters. Deliberately structural only: no paths, asset
/// names, connection labels or credentials are stored here.
#[derive(Debug)]
pub struct Metrics {
    started_at: Instant,
    requests_total: AtomicU64,
    inflight: AtomicU64,
    status_2xx: AtomicU64,
    status_3xx: AtomicU64,
    status_4xx: AtomicU64,
    status_5xx: AtomicU64,
    latency_sum_ms: AtomicU64,
    latency_max_ms: AtomicU64,
    latency_buckets: [AtomicU64; 12],
    latency_overflow: AtomicU64,
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            requests_total: AtomicU64::new(0),
            inflight: AtomicU64::new(0),
            status_2xx: AtomicU64::new(0),
            status_3xx: AtomicU64::new(0),
            status_4xx: AtomicU64::new(0),
            status_5xx: AtomicU64::new(0),
            latency_sum_ms: AtomicU64::new(0),
            latency_max_ms: AtomicU64::new(0),
            latency_buckets: std::array::from_fn(|_| AtomicU64::new(0)),
            latency_overflow: AtomicU64::new(0),
        }
    }

    fn record(&self, status: u16, elapsed: Duration) {
        self.requests_total.fetch_add(1, Ordering::Relaxed);
        match status {
            200..=299 => self.status_2xx.fetch_add(1, Ordering::Relaxed),
            300..=399 => self.status_3xx.fetch_add(1, Ordering::Relaxed),
            400..=499 => self.status_4xx.fetch_add(1, Ordering::Relaxed),
            _ => self.status_5xx.fetch_add(1, Ordering::Relaxed),
        };
        let ms = elapsed.as_millis() as u64;
        self.latency_sum_ms.fetch_add(ms, Ordering::Relaxed);
        self.latency_max_ms.fetch_max(ms, Ordering::Relaxed);
        if let Some(index) = LATENCY_BOUNDS_MS.iter().position(|bound| ms <= *bound) {
            self.latency_buckets[index].fetch_add(1, Ordering::Relaxed);
        } else {
            self.latency_overflow.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn percentile(&self, percent: u64) -> u64 {
        let total = self.requests_total.load(Ordering::Relaxed);
        if total == 0 {
            return 0;
        }
        let target = total.saturating_mul(percent).div_ceil(100);
        let mut seen = 0;
        for (index, bucket) in self.latency_buckets.iter().enumerate() {
            seen += bucket.load(Ordering::Relaxed);
            if seen >= target {
                return LATENCY_BOUNDS_MS[index];
            }
        }
        30000
    }

    fn snapshot(&self, app: &Application) -> Value {
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "uptimeSeconds": self.started_at.elapsed().as_secs(),
            "requests": {
                "total": self.requests_total.load(Ordering::Relaxed),
                "inflight": self.inflight.load(Ordering::Relaxed),
                "status2xx": self.status_2xx.load(Ordering::Relaxed),
                "status3xx": self.status_3xx.load(Ordering::Relaxed),
                "status4xx": self.status_4xx.load(Ordering::Relaxed),
                "status5xx": self.status_5xx.load(Ordering::Relaxed),
            },
            "latencyMs": {
                "p50": self.percentile(50),
                "p95": self.percentile(95),
                "p99": self.percentile(99),
                "max": self.latency_max_ms.load(Ordering::Relaxed),
                "sum": self.latency_sum_ms.load(Ordering::Relaxed),
            },
            "store": {
                "schemaVersion": app.store().schema_version().unwrap_or(-1),
                "tables": app.store().table_count().unwrap_or(-1),
            }
        })
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct InvokeRequest {
    name: String,
    #[serde(default)]
    args: Value,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let application = Arc::new(Application::from_env().expect("platform application"));
    let _ = local_models::Manager::global();
    info!(
        path = %application.store().path().display(),
        schema = application.store().schema_version().unwrap_or(-1),
        tables = application.store().table_count().unwrap_or(-1),
        "store ready"
    );
    jobs::spawn_worker((*application).clone());
    application.spawn_trigger_worker();
    application.spawn_notification_worker();
    let write_token = std::env::var("DIGILEGACY_API_TOKEN")
        .ok()
        .filter(|token| !token.trim().is_empty());
    if write_token.is_some() {
        info!("Platform API write token enabled");
    } else {
        info!("Platform API write token not configured; write routes stay closed");
    }
    let web_dir = resolve_web_dir();
    if let Some(dir) = &web_dir {
        info!(path = %dir.display(), "serving Web console from the same origin");
    } else {
        info!("Web console static files not found; API-only mode");
    }
    let allowed_hosts = configured_allowed_hosts();
    let app = router(AppState {
        app: application,
        write_token,
        metrics: Arc::new(Metrics::new()),
        web_dir,
        allowed_hosts,
    });
    let addr: SocketAddr = std::env::var("DIGILEGACY_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8787".to_string())
        .parse()
        .expect("DIGILEGACY_BIND must be host:port");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind platform api");
    info!("DigiLegacy Platform API listening on {addr}");
    axum::serve(listener, app).await.expect("platform api");
}

pub fn router(state: AppState) -> Router {
    let metrics = state.metrics.clone();
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/metrics", get(metrics_snapshot))
        .route("/api/v1/commands", get(commands))
        .route("/api/v1/overview", get(overview))
        .route("/api/v1/audit", get(audit_list))
        .route("/api/v1/audit/verify", post(audit_verify))
        .route("/api/v1/audit/reanchor", post(audit_reanchor))
        .route("/api/v1/assets", get(assets_list).post(assets_create))
        .route("/api/v1/assets/discover", get(assets_discover))
        .route("/api/v1/assets/bulk", post(assets_bulk_create))
        .route(
            "/api/v1/assets/{id}/attachments",
            get(asset_attachments_list).post(asset_attachment_create),
        )
        .route(
            "/api/v1/attachments/{id}",
            get(asset_attachment_get).delete(asset_attachment_delete),
        )
        .route(
            "/api/v1/assets/{id}",
            get(asset_get).patch(asset_update).delete(asset_delete),
        )
        .route("/api/v1/plan", get(plan_get))
        .route("/api/v1/plan/profile", patch(plan_profile_set))
        .route("/api/v1/plan/heirs", put(plan_heirs_set))
        .route("/api/v1/trigger/checkin", post(trigger_checkin))
        .route("/api/v1/trigger", patch(trigger_configure))
        .route("/api/v1/trigger/evaluate", post(trigger_evaluate))
        .route("/api/v1/trigger/events", get(trigger_events))
        .route(
            "/api/v1/connections",
            get(connections_list).post(connections_upsert),
        )
        .route("/api/v1/connections/test", post(connections_test))
        .route("/api/v1/connections/{id}", delete(connections_delete))
        .route("/api/v1/local-models", get(local_models_list))
        .route("/api/v1/local-models/discover", get(local_models_discover))
        .route(
            "/api/v1/local-models/{id}/download",
            post(local_model_download),
        )
        .route(
            "/api/v1/local-models/{id}/activate",
            post(local_model_activate),
        )
        .route("/api/v1/local-models/stop", post(local_model_stop))
        .route("/api/v1/notifications", get(notifications_list))
        .route("/api/v1/notifications/send", post(notifications_send))
        .route("/api/v1/policies", get(policies_list))
        .route("/api/v1/policies/sync", post(policy_sync))
        .route("/api/v1/policies/candidates", get(policy_candidates))
        .route(
            "/api/v1/policies/candidates/{id}/decide",
            post(policy_candidate_decide),
        )
        .route("/api/v1/policies/{id}", get(policy_get))
        .route(
            "/api/v1/policies/{id}/provenance",
            patch(policy_provenance_set),
        )
        .route("/api/v1/deliverables/export", post(deliver_export))
        .route("/api/v1/handoff", get(handoff_list))
        .route("/api/v1/handoff/revoke", post(handoff_revoke))
        .route("/api/v1/handoff/passcode", post(handoff_passcode))
        .route("/api/v1/release", get(release_get).put(release_configure))
        .route("/api/v1/claim", get(claim_get))
        .route("/api/v1/claim/tasks/{id}", patch(claim_update))
        .route("/verify/{token}", get(verify_get).post(verify_submit))
        .route(
            "/checkin/{token}",
            get(checkin_link_get).post(checkin_link_post),
        )
        .route("/api/v1/checkup", get(handoff_checkup))
        .route("/api/v1/demo", get(demo_status))
        .route("/api/v1/demo/load", post(demo_load))
        .route("/api/v1/demo/reset", post(demo_reset))
        .route("/api/v1/demo/trigger", post(demo_trigger))
        .route(
            "/family/{token}",
            get(family_handoff).post(family_handoff_submit),
        )
        .route("/api/v1/diagnostics/export", post(diagnostics_export))
        .route("/api/v1/exports/{job_id}", get(download_export))
        .route("/api/v1/jobs/{id}", get(job_detail))
        .route("/api/v1/jobs/{id}/cancel", post(job_cancel))
        .route("/api/v1/events", get(events))
        .route("/api/v1/security", get(security_get))
        .route("/api/v1/security/init", post(security_init))
        .route("/api/v1/security/unlock", post(security_unlock))
        .route("/api/v1/security/recover", post(security_recover))
        .route("/api/v1/security/shares", post(security_shares_create))
        .route(
            "/api/v1/security/shares/recover",
            post(security_shares_recover),
        )
        .route("/api/v1/security/lock", post(security_lock))
        .route(
            "/api/v1/checkpoints",
            get(checkpoints_list).post(checkpoint_create),
        )
        .route("/api/v1/checkpoints/import", post(checkpoint_import))
        .route("/api/v1/checkpoints/{id}/verify", post(checkpoint_verify))
        .route("/api/v1/checkpoints/{id}/drill", post(checkpoint_drill))
        .route("/api/v1/checkpoints/{id}/restore", post(checkpoint_restore))
        .route(
            "/api/v1/checkpoints/{id}/download",
            get(checkpoint_download),
        )
        .route("/api/v1/agent/runs", get(agent_runs).post(agent_runs_start))
        .route("/api/v1/agent/usage", get(agent_usage))
        .route("/api/v1/agent/runs/{id}", get(agent_run_detail))
        .route("/api/v1/agent/runs/{id}/cancel", post(agent_run_cancel))
        .route("/api/v1/agent/runs/{id}/retry", post(agent_run_retry))
        .route("/api/v1/agent/plan", post(agent_plan))
        .route("/api/v1/agent/approvals", get(agent_approvals))
        .route("/api/v1/agent/harness", get(agent_harness))
        .route(
            "/api/v1/agent/skills",
            get(agent_skills).post(agent_skill_upsert),
        )
        .route("/api/v1/agent/skills/{id}", delete(agent_skill_delete))
        .route("/api/v1/drills", get(drills_list).post(drills_record))
        .route(
            "/api/v1/agent/approvals/{id}/decide",
            post(agent_approval_decide),
        )
        .route("/api/v1/invoke", post(invoke))
        .fallback(static_web_or_not_found)
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(state.clone(), host_guard))
        .layer(middleware::from_fn_with_state(metrics, track_metrics))
        .with_state(state)
}

/// Normalize a `Host` header or env allowlist entry (host, host:port or URL)
/// to a lowercase hostname (brackets kept for IPv6, trailing dot removed).
fn normalize_host_token(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };
    let parsed = url::Url::parse(&candidate).ok()?;
    let host = parsed
        .host_str()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

/// Hostnames / reverse-proxy domains explicitly allowed besides localhost and
/// IP literals. Read from `DIGILEGACY_ALLOWED_HOSTS` (comma separated) and the
/// host of `DIGILEGACY_PUBLIC_URL`.
fn configured_allowed_hosts() -> Vec<String> {
    let mut hosts = Vec::new();
    if let Ok(raw) = std::env::var("DIGILEGACY_ALLOWED_HOSTS") {
        for part in raw.split(',') {
            if let Some(host) = normalize_host_token(part) {
                hosts.push(host);
            }
        }
    }
    if let Ok(public_url) = std::env::var("DIGILEGACY_PUBLIC_URL") {
        if let Some(host) = normalize_host_token(&public_url) {
            hosts.push(host);
        }
    }
    hosts.sort();
    hosts.dedup();
    hosts
}

fn host_allowed(host_header: &str, allowed: &[String]) -> bool {
    let Some(normalized) = normalize_host_token(host_header) else {
        return false;
    };
    let bare = normalized.trim_start_matches('[').trim_end_matches(']');
    if bare == "localhost" || bare.ends_with(".localhost") {
        return true;
    }
    if bare.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    allowed
        .iter()
        .any(|entry| entry.trim_start_matches('[').trim_end_matches(']') == bare)
}

/// Reject requests whose `Host` is an arbitrary DNS name (DNS rebinding against
/// a loopback-bound local server). Missing Host (HTTP/1.0, unit tests) is left
/// to the route handlers; browsers always send Host on HTTP/1.1+.
async fn host_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let hosts: Vec<_> = request.headers().get_all(header::HOST).iter().collect();
    if !hosts.is_empty()
        && !hosts.iter().all(|value| {
            value
                .to_str()
                .ok()
                .is_some_and(|host| host_allowed(host, &state.allowed_hosts))
        })
    {
        let error = PlatformError::new(
            "FORBIDDEN",
            "请求 Host 不在允许列表中；通过域名或反向代理访问时请设置 DIGILEGACY_ALLOWED_HOSTS",
        );
        return error_response(error).into_response();
    }
    next.run(request).await
}

async fn track_metrics(
    State(metrics): State<Arc<Metrics>>,
    request: Request,
    next: Next,
) -> Response {
    metrics.inflight.fetch_add(1, Ordering::Relaxed);
    let started = Instant::now();
    let response = next.run(request).await;
    metrics.record(response.status().as_u16(), started.elapsed());
    metrics.inflight.fetch_sub(1, Ordering::Relaxed);
    response
}

async fn health(State(state): State<AppState>) -> Json<Envelope<Value>> {
    Json(Envelope::ok(state.app.health()))
}

async fn metrics_snapshot(State(state): State<AppState>) -> Json<Envelope<Value>> {
    Json(Envelope::ok(state.metrics.snapshot(&state.app)))
}

async fn commands() -> Json<Envelope<Value>> {
    let items: Vec<Value> = generated::COMMANDS
        .iter()
        .map(|command| {
            json!({
                "name": command.name,
                "domain": command.domain,
                "permission": command.permission,
                "http": command.http,
                "requiresUnlock": command.requires_unlock,
                "audit": command.audit,
            })
        })
        .collect();
    Json(Envelope::ok(json!(items)))
}

async fn overview(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "app.overview", json!({}), None)
}

async fn audit_list(
    State(state): State<AppState>,
    Query(input): Query<audit::ListInput>,
) -> impl IntoResponse {
    dispatch(&state, "audit.list", json!(input), None)
}

async fn audit_verify(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "audit.verify", json!({}), None)
}

async fn audit_reanchor(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "audit.reanchor", json!({}), Some(&headers))
}

async fn invoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<InvokeRequest>,
) -> impl IntoResponse {
    let mut args = request.args;
    if request.name == "agent.approvals.decide" {
        args["background"] = json!(true);
    }
    if request.name == "deliver.export" {
        args["wait"] = json!(false);
    }
    dispatch(&state, &request.name, args, Some(&headers))
}

async fn assets_list(
    State(state): State<AppState>,
    Query(input): Query<assets::ListInput>,
) -> impl IntoResponse {
    let (status, envelope) = dispatch(&state, "assets.list", json!(input), None);
    (status, envelope)
}

async fn asset_get(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    let (status, envelope) = dispatch(&state, "assets.get", json!({ "id": id }), None);
    (status, envelope)
}

async fn assets_discover(
    State(state): State<AppState>,
    Query(input): Query<discovery::DiscoverInput>,
) -> impl IntoResponse {
    let (status, envelope) = dispatch(&state, "assets.discover", json!(input), None);
    (status, envelope)
}

async fn assets_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "assets.create", args, Some(&headers))
}

async fn asset_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut args): Json<Value>,
) -> impl IntoResponse {
    args["id"] = json!(id);
    dispatch(&state, "assets.update", args, Some(&headers))
}

async fn asset_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut args): Json<Value>,
) -> impl IntoResponse {
    args["id"] = json!(id);
    dispatch(&state, "assets.delete", args, Some(&headers))
}

async fn assets_bulk_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "assets.bulkCreate", args, Some(&headers))
}

async fn plan_get(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "plan.get", json!({}), None)
}

async fn plan_profile_set(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "plan.profile.set", args, Some(&headers))
}

async fn plan_heirs_set(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "plan.heirs.set", args, Some(&headers))
}

async fn trigger_checkin(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "trigger.checkin", json!({}), Some(&headers))
}

async fn trigger_configure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "trigger.configure", input, Some(&headers))
}

async fn trigger_evaluate(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "trigger.evaluate", json!({}), Some(&headers))
}

async fn local_models_list() -> Json<Envelope<Value>> {
    Json(Envelope::ok(local_models::Manager::global().status()))
}

async fn local_models_discover() -> Json<Envelope<Value>> {
    let discovered = tokio::task::spawn_blocking(local_models::discover_local)
        .await
        .unwrap_or_else(|_| serde_json::json!({ "services": [] }));
    Json(Envelope::ok(discovered))
}

async fn local_model_download(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !authorized_write(&state, Some(&headers)) {
        return error_response(PlatformError::new(
            "AUTH_REQUIRED",
            "下载本地模型需要 Authorization: Bearer <DIGILEGACY_API_TOKEN>",
        ));
    }
    match local_models::Manager::global().start_download(&id) {
        Ok(data) => (StatusCode::OK, Json(Envelope::ok(data))),
        Err(error) => error_response(PlatformError::new(error.code, error.message)),
    }
}

async fn local_model_activate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if !authorized_write(&state, Some(&headers)) {
        return error_response(PlatformError::new(
            "AUTH_REQUIRED",
            "启用本地模型需要 Authorization: Bearer <DIGILEGACY_API_TOKEN>",
        ))
        .into_response();
    }
    match tokio::task::spawn_blocking(move || local_models::Manager::global().activate(&id)).await {
        Ok(Ok(data)) => (StatusCode::OK, Json(Envelope::ok(data))).into_response(),
        Ok(Err(error)) => {
            error_response(PlatformError::new(error.code, error.message)).into_response()
        }
        Err(error) => {
            error_response(PlatformError::new("INTERNAL", error.to_string())).into_response()
        }
    }
}

async fn local_model_stop(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !authorized_write(&state, Some(&headers)) {
        return error_response(PlatformError::new(
            "AUTH_REQUIRED",
            "停止本地模型需要 Authorization: Bearer <DIGILEGACY_API_TOKEN>",
        ))
        .into_response();
    }
    (
        StatusCode::OK,
        Json(Envelope::ok(local_models::Manager::global().stop())),
    )
        .into_response()
}

async fn agent_harness(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "agent.harness.status", json!({}), None)
}

async fn agent_skills(
    State(state): State<AppState>,
    Query(query): Query<Value>,
) -> impl IntoResponse {
    dispatch(&state, "skills.list", query, None)
}

async fn agent_skill_upsert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "skills.upsert", args, Some(&headers))
}

async fn agent_skill_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(&state, "skills.delete", json!({ "id": id }), Some(&headers))
}

async fn drills_list(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "drills.list", json!({}), None)
}

async fn drills_record(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "drills.record", args, Some(&headers))
}

async fn notifications_list(
    State(state): State<AppState>,
    Query(input): Query<notify::ListInput>,
) -> impl IntoResponse {
    dispatch(&state, "notifications.list", json!(input), None)
}

async fn connections_list(
    State(state): State<AppState>,
    Query(query): Query<Value>,
) -> impl IntoResponse {
    dispatch(&state, "connections.list", query, None)
}

async fn connections_upsert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "connections.upsert", args, Some(&headers))
}

async fn connections_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "connections.delete",
        json!({ "id": id }),
        Some(&headers),
    )
}

async fn connections_test(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<Value>>,
) -> Response {
    let input = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    // Probes are blocking; run them off the Tokio runtime.
    match tokio::task::spawn_blocking(move || {
        let (status, Json(envelope)) = dispatch(&state, "connections.test", input, Some(&headers));
        (status, envelope)
    })
    .await
    {
        Ok((status, envelope)) => (status, Json(envelope)).into_response(),
        Err(error) => {
            let envelope =
                Envelope::<Value>::err(PlatformError::new("INTERNAL", error.to_string()));
            (StatusCode::INTERNAL_SERVER_ERROR, Json(envelope)).into_response()
        }
    }
}

async fn notifications_send(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<Value>>,
) -> Response {
    let input = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    // HTTP delivery uses a blocking client; never build/drop it on the Tokio runtime.
    match tokio::task::spawn_blocking(move || {
        let (status, Json(envelope)) =
            dispatch(&state, "notifications.send", input, Some(&headers));
        (status, envelope)
    })
    .await
    {
        Ok((status, envelope)) => (status, Json(envelope)).into_response(),
        Err(error) => {
            error_response(PlatformError::new("INTERNAL", error.to_string())).into_response()
        }
    }
}

async fn trigger_events(
    State(state): State<AppState>,
    Query(input): Query<plan::EventsInput>,
) -> impl IntoResponse {
    dispatch(&state, "trigger.events.list", json!(input), None)
}

async fn policies_list(
    State(state): State<AppState>,
    Query(input): Query<policy::ListInput>,
) -> impl IntoResponse {
    dispatch(&state, "policies.list", json!(input), None)
}

async fn policy_get(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    dispatch(&state, "policies.get", json!({ "id": id }), None)
}

async fn policy_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "policies.sync", input, Some(&headers))
}

#[derive(Debug, Deserialize)]
struct PolicyCandidatesQuery {
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

async fn policy_candidates(
    State(state): State<AppState>,
    Query(input): Query<PolicyCandidatesQuery>,
) -> impl IntoResponse {
    let limit = input
        .limit
        .as_deref()
        .and_then(|value| value.parse::<i64>().ok());
    dispatch(
        &state,
        "policies.candidates.list",
        json!({ "cursor": input.cursor, "limit": limit, "status": input.status }),
        None,
    )
}

async fn policy_candidate_decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut input): Json<Value>,
) -> impl IntoResponse {
    input["id"] = json!(id);
    dispatch(&state, "policies.candidate.decide", input, Some(&headers))
}

#[derive(Debug, Deserialize)]
struct ExportRequest {
    kind: String,
    #[serde(default = "default_locale")]
    locale: String,
}

fn default_locale() -> String {
    "zh-CN".to_string()
}

#[derive(Debug, Deserialize)]
struct EventQuery {
    #[serde(rename = "runId")]
    run_id: Option<i64>,
    #[serde(rename = "jobId")]
    job_id: Option<String>,
}

async fn events(
    State(state): State<AppState>,
    Query(query): Query<EventQuery>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let app = state.app;
    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let stream = futures_util::stream::unfold(
        (app, query, String::new(), ticker),
        |(app, query, last, mut ticker)| async move {
            ticker.tick().await;
            let payload = if let Some(run_id) = query.run_id {
                match app.dispatch("agent.runs.get", json!({ "id": run_id })) {
                    Ok(run) => json!({ "run": run, "at": chrono::Utc::now().to_rfc3339() }),
                    Err(error) => json!({ "error": error.code, "message": error.message }),
                }
            } else if let Some(job_id) = &query.job_id {
                match app.dispatch("jobs.get", json!({ "id": job_id })) {
                    Ok(job) => json!({ "job": job, "at": chrono::Utc::now().to_rfc3339() }),
                    Err(error) => json!({ "error": error.code, "message": error.message }),
                }
            } else {
                json!({ "error": "INVALID_ARGS", "message": "需要 runId 或 jobId" })
            };
            let text = payload.to_string();
            let event = if text == last {
                Event::default().comment("keepalive")
            } else {
                Event::default().event("snapshot").data(text.clone())
            };
            Some((Ok(event), (app, query, text, ticker)))
        },
    );
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

async fn deliver_export(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ExportRequest>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "deliver.export",
        json!({ "kind": input.kind, "locale": input.locale, "wait": false }),
        Some(&headers),
    )
}

async fn diagnostics_export(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    dispatch(&state, "diagnostics.export", json!({}), Some(&headers))
}

async fn handoff_list(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "deliver.handoff.list", json!({}), None)
}

async fn handoff_revoke(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "deliver.handoff.revoke", json!({}), Some(&headers))
}

async fn handoff_passcode(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "deliver.handoff.passcode", input, Some(&headers))
}

async fn release_get(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "deliver.release.get", json!({}), None)
}

async fn release_configure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "deliver.release.configure", input, Some(&headers))
}

async fn claim_get(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "deliver.claim.get", json!({}), None)
}

async fn claim_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut input): Json<Value>,
) -> impl IntoResponse {
    input["id"] = json!(id);
    dispatch(&state, "deliver.claim.update", input, Some(&headers))
}

async fn handoff_checkup(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "handoff.checkup", json!({}), None)
}

async fn demo_status(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "demo.status", json!({}), None)
}

async fn demo_load(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "demo.load", json!({}), Some(&headers))
}

async fn demo_reset(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "demo.reset", json!({}), Some(&headers))
}

async fn demo_trigger(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    dispatch(&state, "demo.trigger", json!({}), Some(&headers))
}

/// Public read-only family handoff page. The bearer token is the credential;
/// an optional passcode set by the owner adds a second, zero-script form gate.
/// Every response is HTML, never JSON, and is marked no-store/no-referrer/noindex.
async fn family_handoff(State(state): State<AppState>, Path(token): Path<String>) -> Response {
    match state.app.family_handoff(&token) {
        Ok(html) => family_html_response(StatusCode::OK, html),
        Err(error) => family_error_response(&token, &error),
    }
}

async fn family_handoff_submit(
    State(state): State<AppState>,
    Path(token): Path<String>,
    body: Bytes,
) -> Response {
    let raw = String::from_utf8_lossy(&body[..body.len().min(8192)]);
    let fields = parse_form_pairs(&raw);
    let field = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .unwrap_or("")
    };
    let secret = field("claimSecret");
    if !secret.is_empty() {
        return match state.app.family_claim_submit(
            &token,
            field("assetId"),
            field("status"),
            field("note"),
            secret,
        ) {
            Ok(html) => family_html_response(StatusCode::OK, html),
            Err(error) => family_error_response(&token, &error),
        };
    }
    let code = field("code").trim();
    match state.app.family_handoff_verify(&token, code) {
        Ok(html) => family_html_response(StatusCode::OK, html),
        Err(error) => family_error_response(&token, &error),
    }
}

fn parse_form_pairs(raw: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.as_bytes())
        .filter(|(key, _)| !key.is_empty())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

/// Zero-script verifier confirmation page: only holder name, verifier name and
/// confirm/decline buttons; it never lists assets, heirs or contact details.
fn verify_message_html(title: &str, message: &str, action_form: bool, token: &str) -> String {
    let form = if action_form {
        format!(
            "<form method=\"post\" action=\"/verify/{token}\" class=\"actions\"><button type=\"submit\" name=\"decision\" value=\"confirm\" class=\"primary\">确认启动交接</button><button type=\"submit\" name=\"decision\" value=\"decline\" class=\"ghost\">我无法确认 / 拒绝</button></form>",
            token = escape_family_text(token)
        )
    } else {
        String::new()
    };
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><title>{title}</title><style>body{{margin:0;background:#f2f4f1;color:#182330;font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',system-ui,sans-serif;line-height:1.8}}.box{{max-width:600px;margin:10vh auto 0;padding:0 20px}}h1{{font-size:26px;font-weight:800;letter-spacing:-.03em;margin:0 0 10px}}.eyebrow{{margin:0 0 8px;font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase;color:#5a6775}}p{{margin:0 0 12px;color:#344054}}.actions{{display:flex;flex-wrap:wrap;gap:10px;margin-top:20px}}button{{min-height:44px;padding:0 18px;border-radius:9px;font:inherit;font-weight:600;cursor:pointer}}.primary{{border:1px solid #24415f;background:#24415f;color:#fff}}.ghost{{border:1px solid #cfd6cf;background:#fff;color:#344054}}.note{{margin-top:14px;font-size:13px;color:#5a6775}}</style></head><body><main class=\"box\"><p class=\"eyebrow\">DigiLegacy · 见证人确认</p><h1>{title}</h1><p>{message}</p>{form}<p class=\"note\">此页只用于确认或拒绝，不展示任何资产、密码或继承人信息。只有达到确认门槛并经过冷却期后，家人才会收到领取链接。</p></main></body></html>",
        title = escape_family_text(title),
        message = escape_family_text(message),
    )
}

async fn verify_get(State(state): State<AppState>, Path(token): Path<String>) -> Response {
    match state.app.release_prompt(&token) {
        Ok(prompt) => {
            let holder = prompt["holderName"].as_str().unwrap_or("持有人");
            let holder = if holder.trim().is_empty() {
                "持有人"
            } else {
                holder.trim()
            };
            let verifier = prompt["verifierName"].as_str().unwrap_or("见证人");
            let state_name = prompt["state"].as_str().unwrap_or("idle");
            let (title, message, action) = if state_name == "awaiting" {
                (
                    format!("{verifier}，请确认是否启动交接"),
                    format!("{holder} 的数字交接触发链已进入等待见证人确认阶段。请确认 {holder} 确实长时间无法回应，且你愿意作为见证人启动交接。拒绝确认会暂停释放，等待持有人签到或进一步核实。"),
                    true,
                )
            } else if state_name == "cooldown" || state_name == "released" {
                (
                    "确认已收到".to_string(),
                    format!("{holder} 的交接已满足见证人确认条件，正在进入冷却期或已经释放；无需重复确认。"),
                    false,
                )
            } else if state_name == "declined" {
                (
                    "本轮释放已暂停".to_string(),
                    "已有见证人拒绝确认，释放流程已暂停；需要持有人签到或重新触发后再处理。"
                        .to_string(),
                    false,
                )
            } else {
                (
                    "当前不在确认阶段".to_string(),
                    "触发链尚未进入等待见证人确认阶段，本链接暂时无需操作。".to_string(),
                    false,
                )
            };
            family_html_response(
                StatusCode::OK,
                verify_message_html(&title, &message, action, &token),
            )
        }
        Err(error) => family_message_response(&error),
    }
}

async fn verify_submit(
    State(state): State<AppState>,
    Path(token): Path<String>,
    body: Bytes,
) -> Response {
    let raw = String::from_utf8_lossy(&body[..body.len().min(2048)]);
    let fields = parse_form_pairs(&raw);
    let decision = fields
        .iter()
        .find(|(key, _)| key == "decision")
        .map(|(_, value)| value.as_str())
        .unwrap_or("");
    match state.app.release_decide(&token, decision) {
        Ok(result) => {
            let name = result["verifierName"].as_str().unwrap_or("见证人");
            let (title, message) = match result["state"].as_str().unwrap_or("") {
                "cooldown" => (
                    "已确认，进入冷却期",
                    format!("{name} 的确认已记录。已达到确认门槛，进入 {} 小时冷却期；冷却期间持有人可签到取消，到期后才会释放家人领取链接。", result["coolingHours"].as_i64().unwrap_or(0)),
                ),
                "released" => (
                    "已确认，交接已释放",
                    format!("{name} 的确认已记录，已达到确认门槛且冷却期结束，家人领取链接已释放。"),
                ),
                "declined" => (
                    "已记录拒绝，释放暂停",
                    format!("{name} 选择了拒绝确认，本轮释放已暂停；需要持有人签到或重新核实后再触发。"),
                ),
                other => (
                    "确认已记录",
                    format!("{name} 的操作已记录（当前状态：{other}）。"),
                ),
            };
            family_html_response(
                StatusCode::OK,
                verify_message_html(title, &message, false, &token),
            )
        }
        Err(error) => family_message_response(&error),
    }
}

/// 邮件签到链接页：GET 只渲染确认按钮，不改变任何状态；POST 才执行签到，
/// 因此邮件安全扫描器的链接预取不会误触发签到（对标 lastsignal 的
/// GET 确认页 + POST 完成两步流程）。
fn checkin_page(title: &str, message: &str, token: Option<&str>) -> String {
    let form = match token {
        Some(token) => format!(
            "<form method=\"post\" action=\"/checkin/{token}\" class=\"actions\"><button type=\"submit\" class=\"primary\">我一切安好，确认签到</button></form>",
            token = escape_family_text(token)
        ),
        None => String::new(),
    };
    let note = if token.is_some() {
        "打开本页不会自动签到，必须点击按钮才算完成。签到链接只能使用一次；任何一次签到或新的提醒都会让旧链接失效。本页不展示资产、密码或继承人信息。"
    } else {
        "本页不展示资产、密码或继承人信息。"
    };
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title><style>body{{margin:0;background:#f2f4f1;color:#182330;font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',system-ui,sans-serif;line-height:1.8}}.box{{max-width:600px;margin:10vh auto 0;padding:0 20px}}h1{{font-size:26px;font-weight:800;letter-spacing:-.03em;margin:0 0 10px}}.eyebrow{{margin:0 0 8px;font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase;color:#5a6775}}p{{margin:0 0 12px;color:#344054}}.actions{{display:flex;flex-wrap:wrap;gap:10px;margin-top:20px}}button{{min-height:44px;padding:0 18px;border-radius:9px;font:inherit;font-weight:600;cursor:pointer}}.primary{{border:1px solid #24415f;background:#24415f;color:#fff}}.note{{margin-top:14px;font-size:13px;color:#5a6775}}</style></head><body><main class=\"box\"><p class=\"eyebrow\">DigiLegacy · 签到确认</p><h1>{title}</h1><p>{message}</p>{form}<p class=\"note\">{note}</p></main></body></html>",
        title = escape_family_text(title),
        message = escape_family_text(message),
        note = note,
    )
}

async fn checkin_link_get(State(state): State<AppState>, Path(token): Path<String>) -> Response {
    let valid = state
        .app
        .checkin_link_state(&token)
        .map(|value| value["valid"].as_bool().unwrap_or(false))
        .unwrap_or(false);
    if valid {
        family_html_response(
            StatusCode::OK,
            checkin_page(
                "确认签到",
                "点击下方按钮完成签到。签到会重置触发计时，并撤回等待中的交接流程。",
                Some(&token),
            ),
        )
    } else {
        family_html_response(
            StatusCode::GONE,
            checkin_page(
                "签到链接已失效",
                "这个签到链接已被使用、被新的提醒替换，或从未存在。请登录控制台完成签到。",
                None,
            ),
        )
    }
}

async fn checkin_link_post(State(state): State<AppState>, Path(token): Path<String>) -> Response {
    match state.app.checkin_via_token(&token) {
        Ok(result) => {
            let next: String = result["nextCheckAt"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            let message = if next.is_empty() {
                "签到成功，触发计时已重置，等待中的交接流程已一并撤回。".to_string()
            } else {
                format!("签到成功，触发计时已重置。下一次签到日期：{next}。等待中的交接流程已一并撤回。")
            };
            family_html_response(StatusCode::OK, checkin_page("已确认签到", &message, None))
        }
        Err(error) => {
            let status = StatusCode::from_u16(error.http_status)
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            family_html_response(status, checkin_page("签到未完成", &error.message, None))
        }
    }
}

fn family_message_response(error: &PlatformError) -> Response {
    let status =
        StatusCode::from_u16(error.http_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let title = if error.code == "NOT_FOUND" {
        "链接无效"
    } else {
        "暂时无法处理"
    };
    family_html_response(status, family_message_page(title, &error.message))
}

fn family_error_response(token: &str, error: &PlatformError) -> Response {
    if error.code == "RATE_LIMITED" {
        let retry_after = error
            .details
            .as_ref()
            .and_then(|details| details.get("retryAfterSeconds"))
            .and_then(Value::as_u64);
        return family_html_response_with_retry(
            StatusCode::TOO_MANY_REQUESTS,
            family_passcode_page(token, &error.message),
            retry_after,
        );
    }
    if error.code == "AUTH_REQUIRED" {
        let message = if error.message.contains("不正确") {
            "口令不正确，请重新输入。"
        } else {
            ""
        };
        return family_html_response(
            StatusCode::UNAUTHORIZED,
            family_passcode_page(token, message),
        );
    }
    let status =
        StatusCode::from_u16(error.http_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let (title, message) = match error.code.as_str() {
        "NOT_FOUND" => ("领取链接无效或已撤销", error.message.clone()),
        "CONFLICT" => ("领取页暂未开放", error.message.clone()),
        "VAULT_LOCKED" => ("领取页暂时关闭", error.message.clone()),
        _ => (
            "领取页暂时无法打开",
            "系统暂时无法打开领取页，请稍后再试。".to_string(),
        ),
    };
    family_html_response(status, family_message_page(title, &message))
}

/// Zero-script passcode gate: a plain POST form to the same link, protected
/// by the existing CSP (`form-action 'self'`), no-store and no-referrer.
fn family_passcode_page(token: &str, error: &str) -> String {
    let action = escape_family_text(&format!("/family/{token}"));
    let error_html = if error.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=\"gate-error\" role=\"alert\">{}</p>",
            escape_family_text(error)
        )
    };
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><meta name=\"referrer\" content=\"no-referrer\"><title>请输入家人领取口令</title><style>body{{margin:0;background:#f2f4f1;color:#182330;font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',system-ui,sans-serif;line-height:1.75}}.box{{max-width:480px;margin:12vh auto 0;padding:0 20px}}.eyebrow{{margin:0 0 8px;font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase;color:#5a6775}}h1{{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:26px;font-weight:800;letter-spacing:-.03em;margin:0 0 10px}}p{{margin:0 0 12px;color:#344054}}.card{{margin-top:18px;padding:22px 22px 20px;border:1px solid #e3e7e2;border-radius:16px;background:#fff;box-shadow:0 1px 2px rgba(32,37,31,.04),0 10px 28px rgba(32,37,31,.05)}}label{{display:block;margin-bottom:8px;font-size:13px;font-weight:600;color:#182330}}input{{box-sizing:border-box;width:100%;height:46px;padding:0 14px;border:1px solid #cfd6cf;border-radius:10px;font:inherit;font-size:20px;letter-spacing:.18em;color:#182330;background:#fff}}input:focus{{outline:2px solid #24415f;outline-offset:2px;border-color:#24415f}}button{{margin-top:14px;width:100%;height:44px;border:0;border-radius:10px;background:#24415f;color:#fff;font:inherit;font-size:15px;font-weight:600;cursor:pointer}}button:hover{{background:#1c344e}}.hint{{margin:12px 0 0;font-size:12.5px;color:#5a6775}}.gate-error{{margin:0 0 12px;padding:10px 12px;border:1px solid #e6c9c1;border-radius:10px;background:#fbf1ee;color:#8b3a2a;font-size:13.5px}}.foot{{margin-top:16px;font-size:12.5px;color:#5a6775}}a{{color:#24415f;font-weight:600}}</style></head><body><main class=\"box\"><p class=\"eyebrow\">DigiLegacy · 家人领取页</p><h1>请输入家人领取口令</h1><p>持有人为这份交接内容设置了口令。请向持有人索取口令后继续，链接本身不足以查看内容。</p><div class=\"card\">{error}<form method=\"post\" action=\"{action}\"><label for=\"family-code\">6–12 位数字口令</label><input id=\"family-code\" name=\"code\" type=\"password\" inputmode=\"numeric\" pattern=\"[0-9]{{6,12}}\" minlength=\"6\" maxlength=\"12\" autocomplete=\"off\" required autofocus><button type=\"submit\">查看交接内容</button></form><p class=\"hint\">口令由持有人单独告知；忘记口令请联系持有人重新确认。口令是二次确认，不替代平台官方身份核验。</p></div><p class=\"foot\"><a href=\"/\">返回 DigiLegacy 首页</a></p></main></body></html>",
        error = error_html,
        action = action,
    )
}

fn escape_family_text(value: &str) -> String {
    html_escape::encode_quoted_attribute(value).into_owned()
}

fn family_html_response(status: StatusCode, html: String) -> Response {
    family_html_response_with_retry(status, html, None)
}

fn family_html_response_with_retry(
    status: StatusCode,
    html: String,
    retry_after: Option<u64>,
) -> Response {
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .header("referrer-policy", "no-referrer")
        .header("x-robots-tag", "noindex, nofollow")
        .header("x-content-type-options", "nosniff")
        .header("x-frame-options", "DENY")
        .header(
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        );
    if let Some(seconds) = retry_after {
        builder = builder.header(header::RETRY_AFTER, seconds.max(1).to_string());
    }
    builder.body(Body::from(html)).unwrap_or_else(|error| {
        error_response(PlatformError::new("INTERNAL", error.to_string())).into_response()
    })
}

fn family_message_page(title: &str, message: &str) -> String {
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title><style>body{{margin:0;background:#f2f4f1;color:#182330;font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',system-ui,sans-serif;line-height:1.75}}.box{{max-width:560px;margin:12vh auto 0;padding:0 20px}}h1{{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:26px;font-weight:800;letter-spacing:-.03em;margin:0 0 10px}}.eyebrow{{margin:0 0 8px;font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase;color:#5a6775}}p{{margin:0 0 12px;color:#344054}}a{{color:#24415f;font-weight:600}}</style></head><body><main class=\"box\"><p class=\"eyebrow\">DigiLegacy · 家人领取页</p><h1>{title}</h1><p>{message}</p><p><a href=\"/\">返回 DigiLegacy 首页</a></p></main></body></html>",
        title = escape_family_text(title),
        message = escape_family_text(message),
    )
}

async fn download_export(State(state): State<AppState>, Path(job_id): Path<String>) -> Response {
    match state.app.security_status() {
        Ok(status) if status["locked"].as_bool() == Some(true) => {
            return error_response(PlatformError::new(
                "VAULT_LOCKED",
                "保险库已锁定；请先执行 security.unlock",
            ))
            .into_response();
        }
        Ok(_) => {}
        Err(error) => return error_response(error).into_response(),
    }
    match state.app.read_export(&job_id) {
        Ok((file_name, bytes)) => {
            let file_name = safe_download_name(&file_name);
            Response::builder()
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file_name}\""),
            )
            .header(header::CACHE_CONTROL, "no-store")
            .header("x-content-type-options", "nosniff")
            .header("referrer-policy", "no-referrer")
            .header(
                "content-security-policy",
                "default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
            )
            .body(Body::from(bytes))
            .unwrap_or_else(|error| {
                error_response(PlatformError::new("INTERNAL", error.to_string())).into_response()
            })
        }
        Err(error) => error_response(error).into_response(),
    }
}

/// Restrict an export download filename to a small ASCII allowlist so it can
/// never break out of the quoted Content-Disposition value.
fn safe_download_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') || cleaned.len() > 128 {
        "digilegacy-export.html".to_string()
    } else {
        cleaned
    }
}

async fn policy_provenance_set(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut input): Json<Value>,
) -> impl IntoResponse {
    input["id"] = json!(id);
    dispatch(&state, "policies.provenance.set", input, Some(&headers))
}

async fn asset_attachments_list(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "assets.attachments.list",
        json!({ "assetId": id }),
        None,
    )
}

async fn asset_attachment_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut input): Json<Value>,
) -> impl IntoResponse {
    input["assetId"] = json!(id);
    dispatch(&state, "assets.attachments.create", input, Some(&headers))
}

async fn asset_attachment_get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(&state, "assets.attachments.get", json!({ "id": id }), None)
}

async fn asset_attachment_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "assets.attachments.delete",
        json!({ "id": id }),
        Some(&headers),
    )
}

async fn checkpoints_list(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "security.checkpoint.list", json!({}), None)
}

async fn checkpoint_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.checkpoint.create", input, Some(&headers))
}

async fn checkpoint_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.checkpoint.import", input, Some(&headers))
}

async fn checkpoint_verify(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "security.checkpoint.verify",
        json!({ "id": id }),
        None,
    )
}

async fn checkpoint_drill(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "security.checkpoint.drill",
        json!({ "id": id }),
        None,
    )
}

async fn checkpoint_restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "security.checkpoint.restore",
        json!({ "id": id }),
        Some(&headers),
    )
}

async fn checkpoint_download(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "security.checkpoint.export",
        json!({ "id": id }),
        None,
    )
}

async fn security_get(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "security.status", json!({}), None)
}

async fn security_init(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.init", input, Some(&headers))
}

async fn security_unlock(
    State(state): State<AppState>,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.unlock", input, None)
}

async fn security_recover(
    State(state): State<AppState>,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.recover", input, None)
}

async fn security_shares_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.shares.create", input, Some(&headers))
}

async fn security_shares_recover(
    State(state): State<AppState>,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "security.shares.recover", input, None)
}

async fn security_lock(State(state): State<AppState>) -> impl IntoResponse {
    dispatch(&state, "security.lock", json!({}), None)
}

async fn agent_run_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(&state, "agent.runs.get", json!({ "id": id }), None)
}

async fn agent_plan(State(state): State<AppState>, Json(input): Json<Value>) -> impl IntoResponse {
    dispatch(&state, "agent.runs.plan", input, None)
}

async fn agent_run_cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "agent.runs.cancel",
        json!({ "id": id }),
        Some(&headers),
    )
}

async fn agent_run_retry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "agent.runs.retry",
        json!({ "id": id }),
        Some(&headers),
    )
}

async fn agent_runs_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> impl IntoResponse {
    dispatch(&state, "agent.runs.start", input, Some(&headers))
}

async fn agent_approvals(
    State(state): State<AppState>,
    Query(input): Query<approvals::ListInput>,
) -> impl IntoResponse {
    dispatch(&state, "agent.approvals.list", json!(input), None)
}

async fn agent_approval_decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut input): Json<Value>,
) -> impl IntoResponse {
    input["id"] = json!(id);
    input["background"] = json!(true);
    dispatch(&state, "agent.approvals.decide", input, Some(&headers))
}

async fn job_detail(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    dispatch(&state, "jobs.get", json!({ "id": id }), None)
}

async fn job_cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    dispatch(&state, "jobs.cancel", json!({ "id": id }), Some(&headers))
}

async fn agent_runs(
    State(state): State<AppState>,
    Query(query): Query<Value>,
) -> impl IntoResponse {
    let (status, envelope) = dispatch(&state, "agent.runs.list", query, None);
    (status, envelope)
}

#[derive(Debug, Deserialize)]
struct UsageQuery {
    #[serde(default)]
    days: Option<i64>,
}

async fn agent_usage(
    State(state): State<AppState>,
    Query(query): Query<UsageQuery>,
) -> impl IntoResponse {
    dispatch(
        &state,
        "agent.usage.summary",
        json!({ "days": query.days }),
        None,
    )
}

fn error_response(error: PlatformError) -> (StatusCode, Json<Envelope<Value>>) {
    let status =
        StatusCode::from_u16(error.http_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(Envelope::err(error)))
}

fn dispatch(
    state: &AppState,
    name: &str,
    args: Value,
    headers: Option<&HeaderMap>,
) -> (StatusCode, Json<Envelope<Value>>) {
    let spec = match generated::find(name) {
        Some(spec) => spec,
        None => return error_response(PlatformError::not_found(&format!("命令 {name}"))),
    };

    let permission = Permission::parse(spec.permission);
    if permission
        .map(|value| !value.allowed_on_http())
        .unwrap_or(true)
    {
        return error_response(PlatformError::new(
            "FORBIDDEN",
            "该命令不允许通过 Platform API 执行；请在本地 CLI 或桌面端完成",
        ));
    }
    if permission
        .map(Permission::requires_http_write_token)
        .unwrap_or(false)
        && !authorized_write(state, headers)
    {
        return error_response(PlatformError::new(
            "AUTH_REQUIRED",
            "写命令需要 Authorization: Bearer <DIGILEGACY_API_TOKEN>",
        ));
    }

    let result = state.app.dispatch(name, args);

    match result {
        Ok(data) => (StatusCode::OK, Json(Envelope::ok(data))),
        Err(error) => error_response(error),
    }
}

fn authorized_write(state: &AppState, headers: Option<&HeaderMap>) -> bool {
    let expected = match state.write_token.as_deref() {
        Some(token) => token.as_bytes(),
        None => return false,
    };
    let provided = headers
        .and_then(|headers| headers.get(header::AUTHORIZATION))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::as_bytes)
        .unwrap_or(&[]);
    if provided.is_empty() || provided.len() != expected.len() {
        return false;
    }
    let mut diff = 0u8;
    for (left, right) in provided.iter().zip(expected.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(Envelope::<Value>::err(PlatformError::not_found("路由"))),
    )
}

/// Locate the built Web console. Explicit env wins; otherwise use the
/// `<prefix>/bin/../web` layout created by `packaging/install.sh`, then the
/// repository's `web/dist` for local development.
fn resolve_web_dir() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("DIGILEGACY_WEB_DIR") {
        let dir = PathBuf::from(value);
        if dir.join("index.html").is_file() {
            return Some(dir);
        }
        info!(path = %dir.display(), "DIGILEGACY_WEB_DIR has no index.html; Web console disabled");
        return None;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            let installed = bin_dir.join("..").join("web");
            if installed.join("index.html").is_file() {
                return Some(installed);
            }
        }
    }
    let dev = PathBuf::from("web").join("dist");
    if dev.join("index.html").is_file() {
        return Some(dev);
    }
    None
}

fn static_mime(path: &std::path::Path) -> String {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let essence = mime.essence_str();
    if essence.starts_with("text/")
        || matches!(
            essence,
            "application/json"
                | "application/javascript"
                | "application/xml"
                | "application/manifest+json"
        )
    {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_string()
    }
}

/// Serve the built SPA from the same origin as the API so a local install works
/// at `http://127.0.0.1:8787/` without nginx. Unknown `/api/*` and `/family/*`
/// paths keep the JSON/HTML contracts; extensionless GETs fall back to
/// `index.html` for Vue history routes. Any `..`, `.`, `%` or backslash is
/// rejected before joining with the Web root, and canonicalization prevents
/// symlinks from escaping it.
async fn static_web_or_not_found(
    State(state): State<AppState>,
    method: Method,
    uri: Uri,
) -> Response {
    let path = uri.path();
    if path.starts_with("/api/")
        || path == "/api"
        || path.starts_with("/family/")
        || path == "/family"
        || path.starts_with("/checkin/")
        || path == "/checkin"
        || path.starts_with("/verify/")
        || path == "/verify"
    {
        return not_found().await.into_response();
    }
    let Some(root) = state.web_dir.as_deref() else {
        return not_found().await.into_response();
    };
    if method != Method::GET && method != Method::HEAD {
        return (
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, "GET, HEAD")],
            Json(Envelope::<Value>::err(PlatformError::new(
                "METHOD_NOT_ALLOWED",
                "静态资源只支持 GET/HEAD",
            ))),
        )
            .into_response();
    }
    let relative = path.trim_start_matches('/');
    if relative.contains('%')
        || relative.contains('\\')
        || relative.contains('\0')
        || relative
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
    {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }
    let last = relative.rsplit('/').next().unwrap_or("");
    let has_extension = last.contains('.');
    let candidate = if relative.is_empty() {
        root.join("index.html")
    } else if has_extension {
        root.join(relative)
    } else {
        root.join("index.html")
    };
    let Ok(root_canon) = tokio::fs::canonicalize(root).await else {
        return not_found().await.into_response();
    };
    let Ok(file_canon) = tokio::fs::canonicalize(&candidate).await else {
        return not_found().await.into_response();
    };
    if !file_canon.starts_with(&root_canon) || !file_canon.is_file() {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }
    let Ok(bytes) = tokio::fs::read(&file_canon).await else {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    };
    let is_index = file_canon.file_name().and_then(|value| value.to_str()) == Some("index.html");
    let cache = if is_index {
        "no-cache"
    } else if relative.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&static_mime(&file_canon))
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("same-origin"),
    );
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    (StatusCode::OK, headers, body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_contracts as contracts;
    use tower::ServiceExt;

    fn test_app() -> AppState {
        test_app_with_token(None)
    }

    fn test_app_with_token(token: Option<&str>) -> AppState {
        let app = Application::with_config_key(
            Arc::new(digilegacy_store::Store::open_in_memory(None).unwrap()),
            [3u8; 32],
        );
        policy::seed_if_empty(app.store()).unwrap();
        AppState {
            app: Arc::new(app),
            write_token: token.map(str::to_string),
            metrics: Arc::new(Metrics::new()),
            web_dir: None,
            allowed_hosts: Vec::new(),
        }
    }

    #[tokio::test]
    async fn unknown_route_is_counted_by_middleware() {
        let state = test_app();
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/does-not-exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let Json(envelope) = metrics_snapshot(State(state)).await;
        assert_eq!(envelope.data.unwrap()["requests"]["total"], 1);
    }

    #[tokio::test]
    async fn same_origin_web_console_serves_spa_and_assets_safely() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("digilegacy-web-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::write(
            root.join("index.html"),
            "<!doctype html><div id=\"app\"></div>",
        )
        .unwrap();
        std::fs::write(root.join("assets/app-abc.js"), "console.log('ok')").unwrap();
        let mut state = test_app();
        state.web_dir = Some(root.clone());
        let app = router(state);

        let index = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(index.status(), StatusCode::OK);
        assert_eq!(
            index.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            index.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache"
        );
        let body = axum::body::to_bytes(index.into_body(), 1024 * 1024)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("id=\"app\""));

        let spa = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(spa.status(), StatusCode::OK);
        assert_eq!(
            spa.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );

        let asset = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/assets/app-abc.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(asset.status(), StatusCode::OK);
        assert_eq!(
            asset.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            asset.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=31536000, immutable"
        );

        let missing_asset = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/assets/missing.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_asset.status(), StatusCode::NOT_FOUND);

        let traversal = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/..%2f..%2fetc/passwd")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(traversal.status(), StatusCode::NOT_FOUND);

        let api_missing = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/missing")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(api_missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            api_missing.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/json"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn metrics_endpoint_exposes_counters_without_secrets() {
        let state = test_app();
        state.metrics.record(200, Duration::from_millis(12));
        let Json(envelope) = metrics_snapshot(State(state)).await;
        assert!(envelope.success);
        let data = envelope.data.as_ref().unwrap();
        assert_eq!(data["requests"]["total"], 1);
        assert_eq!(data["requests"]["status2xx"], 1);
        assert_eq!(data["latencyMs"]["p95"], 25);
        assert_eq!(data["store"]["schemaVersion"], 22);
        let text = data.to_string().to_lowercase();
        assert!(!text.contains("token"));
        assert!(!text.contains("secret"));
        assert!(!text.contains("asset"));
    }

    fn write_headers(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {token}").parse().unwrap(),
        );
        headers
    }

    #[tokio::test]
    async fn notifications_list_accepts_numeric_query_limit() {
        let state = test_app();
        let response = router(state)
            .oneshot(
                Request::builder()
                    .uri("/api/v1/notifications?limit=10")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn plan_write_routes_update_holder_and_heirs() {
        let state = test_app_with_token(Some("test-token"));
        let profile = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/api/v1/plan/profile")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"name":"林知远"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(profile.status(), StatusCode::OK);

        let heirs = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/plan/heirs")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"heirs":[{"name":"林若岚","role":"配偶","email":"lin@example.com","phone":"13800000001","isExecutor":true}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(heirs.status(), StatusCode::OK);

        let plan = router(state)
            .oneshot(
                Request::builder()
                    .uri("/api/v1/plan")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(plan.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(plan.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let plan: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(plan["data"]["holder"]["name"], "林知远");
        assert_eq!(plan["data"]["heirs"][0]["name"], "林若岚");
        assert_eq!(plan["data"]["heirs"][0]["role"], "executor");
        assert_eq!(plan["data"]["heirs"][0]["email"], "lin@example.com");
        assert_eq!(plan["data"]["heirs"][0]["phone"], "13800000001");
    }

    #[tokio::test]
    async fn plan_write_routes_reject_invalid_heir_email() {
        let state = test_app_with_token(Some("test-token"));
        let response = router(state)
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/plan/heirs")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"heirs":[{"name":"林若岚","email":"foo@"}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn asset_write_routes_accept_token_and_persist_status() {
        let state = test_app_with_token(Some("test-token"));
        let create = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"name":"路由资产","kind":"account"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(create.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&bytes).unwrap();
        let id = created["data"]["id"].as_str().unwrap().to_string();
        assert_eq!(created["data"]["status"], "active");

        let update = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri(format!("/api/v1/assets/{id}"))
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"name":"路由资产","kind":"account","status":"archived"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(update.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(update.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let updated: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(updated["data"]["status"], "archived");

        let no_confirm = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/assets/{id}"))
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"confirm":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_confirm.status(), StatusCode::BAD_REQUEST);

        let deleted = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/assets/{id}"))
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"confirm":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::OK);

        let gone = router(state)
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!("/api/v1/assets/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn diagnostics_export_route_matches_contract() {
        let state = test_app_with_token(Some("test-token"));
        let response = router(state)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/diagnostics/export")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["data"]["audit"]["valid"], true);
        assert_eq!(body["data"]["store"]["schema_version"], 22);
    }

    #[tokio::test]
    // The std guard deliberately serializes process-global vault state across
    // tests; this single-threaded test runtime releases it before the worker exits.
    #[allow(clippy::await_holding_lock)]
    async fn configured_vault_blocks_reads_until_password_unlocks() {
        let _guard = digilegacy_security::test_lock();
        let state = test_app();
        let init = state.app.security_init("correct horse battery").unwrap();
        assert_eq!(init["configured"], true);
        let recovery = init["recoveryCode"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(!recovery.is_empty());
        // A fresh server process starts locked even after the CLI bootstraps it.
        digilegacy_security::session::lock();

        let (status, envelope) = dispatch(&state, "assets.list", json!({}), None);
        assert_eq!(status, StatusCode::LOCKED);
        assert_eq!(envelope.code, "VAULT_LOCKED");

        let export = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/exports/job_does_not_exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(export.status(), StatusCode::LOCKED);

        let (status, envelope) = dispatch(
            &state,
            "security.unlock",
            json!({ "password": "wrong password" }),
            None,
        );
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(envelope.code, "INVALID_ARGS");

        let (status, envelope) = dispatch(
            &state,
            "security.unlock",
            json!({ "password": "correct horse battery" }),
            None,
        );
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.data.as_ref().unwrap()["locked"], false);

        let (status, _) = dispatch(&state, "assets.list", json!({}), None);
        assert_eq!(status, StatusCode::OK);

        let (status, envelope) = dispatch(&state, "security.lock", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.data.as_ref().unwrap()["locked"], true);
        let (status, _) = dispatch(&state, "assets.list", json!({}), None);
        assert_eq!(status, StatusCode::LOCKED);

        let (status, envelope) = dispatch(
            &state,
            "security.recover",
            json!({ "code": recovery }),
            None,
        );
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.data.as_ref().unwrap()["locked"], false);
        let (status, _) = dispatch(&state, "assets.list", json!({}), None);
        assert_eq!(status, StatusCode::OK);
    }

    #[test]
    fn generated_contract_is_visible_to_http() {
        let spec = contracts::find_command("assets.list").expect("assets.list");
        assert_eq!(spec.http, "GET /api/v1/assets");
        assert_eq!(spec.permission, "read");
    }

    #[test]
    fn notifications_list_is_available_over_http() {
        let app = test_app();
        let (status, envelope) = dispatch(&app, "notifications.list", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.data.as_ref().unwrap()["total"], 0);
    }

    #[test]
    fn unknown_command_maps_to_404() {
        let app = test_app();
        let (status, _) = dispatch(&app, "nope.nope", json!({}), None);
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn write_command_requires_a_token_over_http() {
        let app = test_app();
        let (status, envelope) = dispatch(&app, "assets.create", json!({}), None);
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(envelope.code, "AUTH_REQUIRED");
    }

    #[test]
    fn valid_token_allows_a_scoped_write() {
        let state = test_app_with_token(Some("test-token"));
        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(
            &state,
            "assets.create",
            json!({ "name": "令牌资产", "kind": "account" }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::OK);
        assert!(envelope.success);
    }

    #[test]
    fn bad_token_is_rejected_for_a_scoped_write() {
        let state = test_app_with_token(Some("test-token"));
        let headers = write_headers("wrong-token");
        let (status, _) = dispatch(
            &state,
            "assets.create",
            json!({ "name": "令牌资产", "kind": "account" }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn connection_config_is_writable_only_with_a_token() {
        let state = test_app_with_token(Some("test-token"));
        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(
            &state,
            "connections.upsert",
            json!({
                "kind": "webhook",
                "label": "family",
                "endpoint": "http://127.0.0.1:8791/hook",
                "token": "secret"
            }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::OK);
        let saved = envelope.data.as_ref().unwrap().clone();
        assert_eq!(saved["source"], "stored");
        assert!(!saved.to_string().contains("secret"));
        let id = saved["id"].as_str().unwrap().to_string();
        let (status, _) = dispatch(
            &state,
            "connections.delete",
            json!({ "id": id }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::OK);
    }

    #[test]
    fn connections_test_is_writable_but_requires_a_write_token() {
        let app = test_app();
        let (status, _) = dispatch(&app, "connections.test", json!({"kind": "webhook"}), None);
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn read_command_serves_real_data() {
        let app = test_app();
        let (status, envelope) = dispatch(&app, "assets.list", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert!(envelope.success);
        let data = envelope.0.data.clone().unwrap();
        assert_eq!(data["total"], 0);
        assert!(data["items"].as_array().unwrap().is_empty());
    }

    #[test]
    fn runtime_start_requires_token_and_exposes_run_detail() {
        let state = test_app_with_token(Some("test-token"));
        let (status, _) = dispatch(
            &state,
            "agent.runs.start",
            json!({ "task": "读取概览", "steps": [{ "tool": "app.overview", "args": {} }] }),
            None,
        );
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(
            &state,
            "agent.runs.start",
            json!({ "task": "读取概览", "steps": [{ "tool": "app.overview", "args": {} }] }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::OK);
        let data = envelope.0.data.unwrap();
        assert_eq!(data["status"], "succeeded");
        let id = data["id"].as_str().unwrap().to_string();
        let (status, envelope) = dispatch(&state, "agent.runs.get", json!({ "id": id }), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.unwrap()["steps"][0]["status"], "done");
    }

    #[test]
    fn approvals_list_and_decide_transition_once() {
        let state = test_app_with_token(Some("test-token"));
        state
            .app
            .store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO agent_approvals (id, run_id, tool, object_key, diff_json, status, created_at)
                     VALUES ('appr_1','run_1','assets.update','3','{}','pending','t1')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let (status, envelope) = dispatch(
            &state,
            "agent.approvals.list",
            json!({ "status": "pending" }),
            None,
        );
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.unwrap()["pending"], 1);

        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(
            &state,
            "agent.approvals.decide",
            json!({ "id": "appr_1", "decision": "approve", "reason": "ok" }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.unwrap()["status"], "approved");

        let (status, _) = dispatch(
            &state,
            "agent.approvals.decide",
            json!({ "id": "appr_1", "decision": "reject" }),
            Some(&headers),
        );
        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[test]
    fn audit_list_is_readable_and_paginated() {
        let state = test_app();
        let (status, envelope) = dispatch(&state, "audit.list", json!({ "limit": 2 }), None);
        assert_eq!(status, StatusCode::OK);
        assert!(envelope.success);
        let page = envelope.0.data.unwrap();
        assert!(page["items"].is_array());
        assert!(page["total"].as_i64().unwrap() >= 0);
    }

    #[tokio::test]
    async fn audit_verify_route_is_open_and_reanchor_requires_the_write_token() {
        let state = test_app_with_token(Some("test-token"));
        let app = router(state);
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/audit/verify")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let verify: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(verify["success"], true);
        assert_eq!(verify["data"]["valid"], true);
        assert_eq!(verify["data"]["chainValid"], true);
        // In-memory stores have no anchor file: verification is chain-only.
        assert_eq!(verify["data"]["anchorStatus"], "none");
        assert!(verify["data"]["anchorId"].is_null());

        // Re-anchoring is a write: no token -> 401, token -> CONFLICT on a memory store.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/audit/reanchor")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/audit/reanchor")
                    .header("authorization", "Bearer test-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[test]
    fn provenance_write_requires_token_and_is_audited() {
        let state = test_app_with_token(Some("test-token"));
        let args = json!({ "id": "1", "status": "verified", "sourceUrl": "https://example.com", "note": "test" });
        let (status, envelope) = dispatch(&state, "policies.provenance.set", args.clone(), None);
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(envelope.0.code, "AUTH_REQUIRED");

        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(&state, "policies.provenance.set", args, Some(&headers));
        assert_eq!(status, StatusCode::OK);
        assert!(envelope.success);
        let data = envelope.0.data.clone().unwrap();
        assert_eq!(data["provenance"]["status"], "verified");

        let (_, envelope) = dispatch(&state, "app.overview", json!({}), None);
        let overview = envelope.0.data.unwrap();
        assert!(overview["activity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "policy.provenance.set"));
    }

    #[test]
    fn policy_sync_requires_a_target_and_decisions_require_a_token() {
        let state = test_app_with_token(Some("test-token"));
        let headers = write_headers("test-token");
        let (status, envelope) = dispatch(&state, "policies.candidates.list", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.unwrap()["total"], 0);

        let (status, envelope) = dispatch(&state, "policies.sync", json!({}), Some(&headers));
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(envelope.0.code, "PROVIDER_UNCONFIGURED");

        let (status, _) = dispatch(
            &state,
            "policies.candidate.decide",
            json!({ "id": "1", "action": "approve" }),
            None,
        );
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn overview_and_plan_are_live() {
        let app = test_app();
        let (status, envelope) = dispatch(&app, "app.overview", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.as_ref().unwrap()["assetsTotal"], 0);

        let (status, envelope) = dispatch(&app, "plan.get", json!({}), None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(envelope.0.data.as_ref().unwrap()["trigger"]["days"], 30);
    }
    #[tokio::test]
    async fn handoff_routes_list_status_and_gate_revoke() {
        let state = test_app_with_token(Some("test-token"));
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/handoff")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        let data = &body["data"];
        assert_eq!(data["released"], false);
        assert_eq!(data["triggerEnabled"], false);
        assert_eq!(data["heirsWithEmail"], 0);
        assert_eq!(data["channelConfigured"], false);
        assert_eq!(data["publicBaseUrl"], "");
        assert!(data["links"].as_array().unwrap().is_empty());

        let unauthorized = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/revoke")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

        let authorized = router(state)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/revoke")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authorized.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(authorized.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["data"]["revoked"], 0);
    }

    #[tokio::test]
    async fn family_passcode_failures_are_throttled_with_429_and_retry_after() {
        let state = test_app_with_token(Some("test-token"));
        let token = "T".repeat(43);
        let digest: String = {
            use sha2::{Digest, Sha256};
            Sha256::digest(token.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        state
            .app
            .store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO heirs (name,email,is_executor,created_at,updated_at)
                     VALUES ('林若岚','sister@example.com',1,'now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO handoff_links (token_hash, trigger_event_id, created_at)
                     VALUES (?1, 1, '2026-12-25T10:00:00+08:00')",
                    [&digest],
                )?;
                conn.execute(
                    "UPDATE dms_config SET enabled=1, trigger_stage=4 WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let saved = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/passcode")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::from(r#"{"passcode":"246810"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);

        for attempt in 0..5 {
            let response = router(state.clone())
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(format!("/family/{token}"))
                        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                        .body(Body::from("code=000000"))
                        .unwrap(),
                )
                .await
                .unwrap();
            if attempt < 4 {
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            } else {
                assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
                let retry: u64 = response
                    .headers()
                    .get(header::RETRY_AFTER)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!(retry > 0 && retry <= 900);
                let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                let html = String::from_utf8(bytes.to_vec()).unwrap();
                assert!(html.contains("口令错误次数过多"));
                assert!(!html.contains("<script"));
                assert!(!html.contains("林若岚"));
            }
        }
        let blocked = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/family/{token}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("code=246810"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(blocked.headers().get(header::RETRY_AFTER).is_some());
        let bytes = axum::body::to_bytes(blocked.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(!html.contains("林若岚"));
        let status = state.app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 0);
    }

    #[tokio::test]
    async fn family_passcode_gate_is_zero_script_and_never_leaks_content_before_verify() {
        let state = test_app_with_token(Some("test-token"));
        let token = "B".repeat(43);
        let digest: String = {
            use sha2::{Digest, Sha256};
            Sha256::digest(token.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        state
            .app
            .store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO heirs (name,email,is_executor,created_at,updated_at)
                     VALUES ('林若岚','sister@example.com',1,'now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO handoff_links (token_hash, trigger_event_id, created_at)
                     VALUES (?1, 1, '2026-12-25T10:00:00+08:00')",
                    [&digest],
                )?;
                conn.execute(
                    "UPDATE dms_config SET enabled=1, trigger_stage=4 WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();

        let unauthorized = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/passcode")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"passcode":"246810"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

        let bad_format = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/passcode")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::from(r#"{"passcode":"123"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_format.status(), StatusCode::BAD_REQUEST);

        let saved = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/passcode")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::from(r#"{"passcode":"246810"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(saved.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["data"]["passcodeEnabled"], true);

        let gate = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri(format!("/family/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gate.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            gate.headers().get("content-security-policy").unwrap(),
            "default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        );
        let bytes = axum::body::to_bytes(gate.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("请输入家人领取口令"));
        assert!(html.contains("<form"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("林若岚"));
        assert!(!html.contains("sister@example.com"));

        let wrong = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/family/{token}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("code=000000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        let bytes = axum::body::to_bytes(wrong.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("口令不正确"));
        assert!(!html.contains("林若岚"));

        let passed = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/family/{token}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("code=246810"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(passed.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(passed.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("林若岚"));
        assert!(!html.contains("<script"));
        let status = state.app.handoff_status(json!({})).unwrap();
        assert_eq!(status["passcodeEnabled"], true);
        assert_eq!(status["links"][0]["useCount"], 1);

        // Removing the passcode restores plain link access.
        let cleared = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/handoff/passcode")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer test-token")
                    .body(Body::from(r#"{"passcode":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cleared.status(), StatusCode::OK);
        let open = router(state)
            .oneshot(
                Request::builder()
                    .uri(format!("/family/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn family_handoff_page_is_private_html_and_closes_on_stage_or_revoke() {
        let state = test_app();
        let token = "A".repeat(43);
        let digest: String = {
            use sha2::{Digest, Sha256};
            Sha256::digest(token.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        state
            .app
            .store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO heirs (name,email,is_executor,created_at,updated_at)
                     VALUES ('林若岚','sister@example.com',1,'now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO handoff_links (token_hash, trigger_event_id, created_at)
                     VALUES (?1, 1, '2026-12-25T10:00:00+08:00')",
                    [&digest],
                )?;
                Ok(())
            })
            .unwrap();

        // Issued but trigger not final yet: 409 HTML, never JSON.
        let early = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri(format!("/family/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(early.status(), StatusCode::CONFLICT);
        assert_eq!(
            early.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        let bytes = axum::body::to_bytes(early.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("领取页暂未开放"));

        state
            .app
            .store()
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET enabled=1, trigger_stage=4 WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let ok = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri(format!("/family/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(
            ok.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert_eq!(ok.headers().get(header::CACHE_CONTROL).unwrap(), "no-store");
        assert_eq!(ok.headers().get("referrer-policy").unwrap(), "no-referrer");
        assert_eq!(
            ok.headers().get("x-robots-tag").unwrap(),
            "noindex, nofollow"
        );
        let bytes = axum::body::to_bytes(ok.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("林若岚"));
        assert!(html.contains("不包含任何密码、私钥或恢复码"));
        assert!(!html.contains("<script"));

        let status = state.app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 1);
        assert_eq!(status["released"], true);

        let (code, _) = dispatch(
            &state,
            "deliver.handoff.revoke",
            json!({}),
            Some(&write_headers("test-token")),
        );
        assert_eq!(
            code,
            StatusCode::UNAUTHORIZED,
            "test_app has no write token"
        );
        state.app.handoff_revoke(json!({})).unwrap();
        let gone = router(state)
            .oneshot(
                Request::builder()
                    .uri(format!("/family/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
        let bytes = axum::body::to_bytes(gone.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("领取链接无效或已撤销"));
        assert!(!html.contains("林若岚"));
    }

    #[tokio::test]
    async fn checkin_link_get_is_read_only_and_post_is_single_use() {
        let state = test_app_with_token(Some("test-token"));
        let token = state
            .app
            .store()
            .write(|conn| {
                Ok(digilegacy_domains::checkin::issue_token(
                    conn,
                    "2026-12-30T00:00:00+00:00",
                )?)
            })
            .unwrap();

        let page = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri(format!("/checkin/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(page.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("确认签到"));
        assert!(html.contains("/checkin/"));
        let checked: i64 = state
            .app
            .store()
            .read(|conn| conn.query_row("SELECT count(*) FROM check_in_log", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(checked, 0, "打开页面（含邮件扫描器预取）不会签到");

        let done = router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/checkin/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(done.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(done.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("已确认签到"));
        let checked: i64 = state
            .app
            .store()
            .read(|conn| conn.query_row("SELECT count(*) FROM check_in_log", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(checked, 1);

        let stale = router(state)
            .oneshot(
                Request::builder()
                    .uri(format!("/checkin/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stale.status(), StatusCode::GONE);
    }

    #[test]
    fn host_allow_policy_blocks_dns_rebinding_names() {
        let allowed = vec!["legacy.example.com".to_string(), "[fd00::10]".to_string()];
        assert!(host_allowed("localhost:8787", &allowed));
        assert!(host_allowed("LOCALHOST.", &allowed));
        assert!(host_allowed("app.localhost:8787", &allowed));
        assert!(host_allowed("127.0.0.1:8787", &allowed));
        assert!(host_allowed("[::1]:8787", &allowed));
        assert!(host_allowed("192.168.1.5:8787", &allowed));
        assert!(host_allowed("legacy.example.com", &allowed));
        assert!(host_allowed("legacy.example.com:443", &allowed));
        assert!(host_allowed("[fd00::10]:8787", &allowed));
        assert!(!host_allowed("evil.example:8787", &allowed));
        assert!(!host_allowed("localhost.evil.example", &allowed));
        assert!(!host_allowed("", &allowed));
        assert!(!host_allowed("not a host", &allowed));
    }

    #[test]
    fn export_download_filename_is_restricted_to_safe_ascii() {
        assert_eq!(
            safe_download_name("digilegacy-report-20260101.html"),
            "digilegacy-report-20260101.html"
        );
        assert_eq!(
            safe_download_name("bad\"; filename=evil.html\r\n"),
            "badfilenameevil.html"
        );
        assert_eq!(
            safe_download_name("../../etc/passwd"),
            "digilegacy-export.html"
        );
        assert_eq!(safe_download_name(""), "digilegacy-export.html");
        assert_eq!(safe_download_name(".hidden"), "digilegacy-export.html");
    }

    #[tokio::test]
    async fn router_rejects_foreign_host_header_and_allows_local_hosts() {
        let mut state = test_app();
        state.allowed_hosts = vec!["legacy.example.com".to_string()];
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .header(header::HOST, "evil.example:8787")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["code"], "FORBIDDEN");
        assert_eq!(body["success"], false);

        for host in [
            "localhost:8787",
            "127.0.0.1:8787",
            "[::1]:8787",
            "legacy.example.com",
        ] {
            let response = router(state.clone())
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/health")
                        .header(header::HOST, host)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "host={host}");
        }
    }
}
