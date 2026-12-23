//! Standalone pure-Rust SAP BTP web server for **Star Paws: Kasimir's Holiday Run**.
//!
//! Built on `sap-btp-rs` (`sap-btp-env`, `sap-btp-observability`, and `sap-xs-router`):
//! - Resolves `$PORT`, `VCAP_APPLICATION`, `VCAP_SERVICES`, and `default-env.json` via [`BtpEnvironment`].
//! - Initializes structured BTP Cloud Logging JSON stdout and `x-correlationid` / `traceparent`
//!   propagation via [`sap_btp_observability`].
//! - Serves the standalone static holiday site (`index.html`, `.wasm`, `.js`, `.webp`, `.spmesh`,
//!   and custom `404.html`) through [`sap_xs_router::XsRouter`] + `xs-app.json` with strict CSP
//!   (`'wasm-unsafe-eval'`), `ETag`/`304`, path-traversal protection, and Gzip compression.
//! - Exposes `/health/live`, `/health/ready`, and secret-free `/diagnostics` with graceful
//!   `SIGTERM` / `SIGINT` shutdown on Cloud Foundry (`binary_buildpack`, `cflinuxfs5`, `64M` RAM).

use std::env;
use std::io::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::State;
use axum::http::header::{
    ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG, HeaderValue, VARY,
};
use axum::http::{Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use flate2::Compression;
use flate2::write::GzEncoder;
use http_body_util::BodyExt as _;
use sap_btp_env::{BtpEnvironment, ServiceQuery, ensure_rustls_ring_provider};
use sap_btp_observability::{LoggingConfig, correlation_id_middleware, init_logging};
use sap_xs_router::{XsAppConfig, XsRouter};
use serde::Serialize;
use tokio::net::TcpListener;
use tracing::{error, info, warn};

const SERVICE_NAME: &str = "star-paws-btp";
const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_LOG_FILTER: &str =
    "star_paws_btp=info,sap_xs_router=info,sap_btp_env=info,sap_btp_observability=info";

#[derive(Clone)]
struct AppState {
    env: BtpEnvironment,
    started_at: Instant,
    site_dir: PathBuf,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
    runtime: &'static str,
    uptime_secs: u64,
}

#[derive(Debug, Serialize)]
struct ApplicationSummary {
    application_name: String,
    space_name: String,
    organization_name: String,
    instance_index: Option<u32>,
    application_uris: Vec<String>,
}

/// Secret-free summary of bound BTP services (never includes `credentials`).
#[derive(Debug, Serialize, PartialEq, Eq)]
struct ServiceSummary {
    name: String,
    instance_name: String,
    label: String,
    plan: String,
    tags: Vec<String>,
}

#[derive(Debug, Serialize)]
struct DiagnosticsResponse {
    service: &'static str,
    version: &'static str,
    runtime: &'static str,
    port: u16,
    uptime_secs: u64,
    application: Option<ApplicationSummary>,
    bound_services_count: usize,
    services: Vec<ServiceSummary>,
}

#[tokio::main]
async fn main() {
    ensure_rustls_ring_provider();

    let btp_env = match BtpEnvironment::load() {
        Ok(env) => env,
        Err(err) => {
            let _ = init_logging(&LoggingConfig::new().with_default_filter(DEFAULT_LOG_FILTER));
            error!(error = %err, "failed to load SAP BTP environment");
            std::process::exit(1);
        }
    };

    let logging_cfg = LoggingConfig::new()
        .with_default_filter(DEFAULT_LOG_FILTER)
        .with_btp_env(&btp_env);
    if let Err(err) = init_logging(&logging_cfg) {
        eprintln!("failed to initialize structured logging: {err}");
    }

    let site_dir = resolve_site_dir();
    let port = btp_env.port();
    let is_cloud_foundry = btp_env.is_cloud_foundry();

    let state = Arc::new(AppState {
        env: btp_env,
        started_at: Instant::now(),
        site_dir: site_dir.clone(),
    });

    let app = match build_app(Arc::clone(&state)) {
        Ok(router) => router,
        Err(err) => {
            error!(site_dir = %site_dir.display(), error = %err, "failed to build XsRouter application");
            std::process::exit(1);
        }
    };

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = match TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(err) => {
            error!(%addr, error = %err, "failed to bind TCP listener");
            std::process::exit(1);
        }
    };

    info!(
        service = SERVICE_NAME,
        version = SERVICE_VERSION,
        %addr,
        site_dir = %site_dir.display(),
        is_cloud_foundry,
        "Star Paws BTP server ready for launch"
    );

    if let Err(err) = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    {
        error!(error = %err, "HTTP server exited with error");
        std::process::exit(1);
    }

    info!("graceful shutdown complete");
}

/// Resolve the directory containing `xs-app.json` and `static/`:
/// 1. `STAR_PAWS_SITE_DIR` env override
/// 2. `./xs-app.json` in current directory (Cloud Foundry `dist/` package layout)
/// 3. `./site/xs-app.json` (local `cargo run -p star-paws-btp` from workspace root)
fn resolve_site_dir() -> PathBuf {
    if let Ok(explicit) = env::var("STAR_PAWS_SITE_DIR") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if Path::new("xs-app.json").is_file() {
        return PathBuf::from(".");
    }
    let workspace_site = PathBuf::from("site");
    if workspace_site.join("xs-app.json").is_file() {
        return workspace_site;
    }
    PathBuf::from(".")
}

fn build_app(state: Arc<AppState>) -> Result<Router, String> {
    let xs_app_path = state.site_dir.join("xs-app.json");
    let raw_cfg = std::fs::read_to_string(&xs_app_path)
        .map_err(|e| format!("reading {}: {e}", xs_app_path.display()))?;
    let xs_cfg = XsAppConfig::from_json_str(&raw_cfg)
        .map_err(|e| format!("parsing {}: {e}", xs_app_path.display()))?;

    let ops_router = Router::new()
        .route("/health/live", get(liveness_handler))
        .route("/health/ready", get(readiness_handler))
        .route("/diagnostics", get(diagnostics_handler))
        .with_state(Arc::clone(&state));

    let router = XsRouter::new(xs_cfg, &state.site_dir)
        .map_err(|e| format!("initializing XsRouter: {e}"))?
        .merge_router(ops_router)
        .into_axum_router()
        .map_err(|e| format!("building Axum router: {e}"))?
        .layer(middleware::from_fn(gzip_compressible_assets_middleware))
        .layer(middleware::from_fn(correlation_id_middleware));

    Ok(router)
}

async fn liveness_handler(
    State(state): State<Arc<AppState>>,
) -> (StatusCode, Json<HealthResponse>) {
    let runtime = if state.env.is_cloud_foundry() {
        "cloud-foundry"
    } else {
        "local"
    };
    (
        StatusCode::OK,
        Json(HealthResponse {
            status: "ok",
            service: SERVICE_NAME,
            version: SERVICE_VERSION,
            runtime,
            uptime_secs: state.started_at.elapsed().as_secs(),
        }),
    )
}

async fn readiness_handler(
    State(state): State<Arc<AppState>>,
) -> (StatusCode, Json<HealthResponse>) {
    let runtime = if state.env.is_cloud_foundry() {
        "cloud-foundry"
    } else {
        "local"
    };
    let index_exists = state.site_dir.join("static").join("index.html").is_file();
    let status_code = if index_exists {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status_code,
        Json(HealthResponse {
            status: if index_exists {
                "ready"
            } else {
                "missing_static_index"
            },
            service: SERVICE_NAME,
            version: SERVICE_VERSION,
            runtime,
            uptime_secs: state.started_at.elapsed().as_secs(),
        }),
    )
}

async fn diagnostics_handler(State(state): State<Arc<AppState>>) -> Json<DiagnosticsResponse> {
    let env = &state.env;
    let runtime = if env.is_cloud_foundry() {
        "cloud-foundry"
    } else {
        "local"
    };

    let application = env.application().map(|app| ApplicationSummary {
        application_name: app.application_name.clone(),
        space_name: app.space_name.clone(),
        organization_name: app.organization_name.clone(),
        instance_index: app.instance_index,
        application_uris: app.application_uris.clone(),
    });

    let mut services: Vec<ServiceSummary> = env
        .find_services(&ServiceQuery::default())
        .into_iter()
        .map(|svc| ServiceSummary {
            name: svc.name.clone(),
            instance_name: svc.instance_name.clone(),
            label: svc.label.clone(),
            plan: svc.plan.clone(),
            tags: svc.tags.clone(),
        })
        .collect();
    services.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.name.cmp(&b.name)));

    Json(DiagnosticsResponse {
        service: SERVICE_NAME,
        version: SERVICE_VERSION,
        runtime,
        port: env.port(),
        uptime_secs: state.started_at.elapsed().as_secs(),
        application,
        bound_services_count: services.len(),
        services,
    })
}

/// Transparently Gzip-compresses `.wasm`, `.spmesh` (`application/octet-stream`), `.js`, `.css`,
/// `.html`, `.json`, and `.svg` responses when the client advertises `Accept-Encoding: gzip`.
/// Already-compressed formats (`.webp`, `.png`, `.jpg`) bypass re-compression automatically.
async fn gzip_compressible_assets_middleware(req: Request<Body>, next: Next) -> Response {
    let is_head = req.method() == Method::HEAD;
    let accepts_gzip = req
        .headers()
        .get(ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|enc| {
            enc.split(',').any(|part| {
                let mut iter = part.trim().split(';');
                let coding = iter.next().unwrap_or("").trim();
                if !coding.eq_ignore_ascii_case("gzip") {
                    return false;
                }
                !iter.any(|param| param.trim().eq_ignore_ascii_case("q=0"))
            })
        });

    let resp = next.run(req).await;
    if is_head || !accepts_gzip || resp.status() != StatusCode::OK {
        return resp;
    }
    if resp.headers().contains_key(CONTENT_ENCODING) {
        return resp;
    }

    let is_compressible = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(should_gzip_mime);

    if !is_compressible {
        return resp;
    }

    let (mut parts, body) = resp.into_parts();
    parts
        .headers
        .insert(VARY, HeaderValue::from_static("Accept-Encoding"));

    let Ok(collected) = body.collect().await else {
        return Response::from_parts(parts, Body::empty());
    };
    let raw_bytes = collected.to_bytes();
    if raw_bytes.len() < 512 {
        return Response::from_parts(parts, Body::from(raw_bytes));
    }

    let mut encoder = GzEncoder::new(Vec::with_capacity(raw_bytes.len() / 2), Compression::fast());
    if encoder.write_all(&raw_bytes).is_err() {
        return Response::from_parts(parts, Body::from(raw_bytes));
    }
    let Ok(compressed) = encoder.finish() else {
        return Response::from_parts(parts, Body::from(raw_bytes));
    };

    if compressed.len() >= raw_bytes.len() {
        return Response::from_parts(parts, Body::from(raw_bytes));
    }

    parts
        .headers
        .insert(CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    if let Ok(len_hdr) = HeaderValue::from_str(&compressed.len().to_string()) {
        parts.headers.insert(CONTENT_LENGTH, len_hdr);
    }
    if let Some(etag) = parts
        .headers
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        && let Some(stripped) = etag.strip_suffix('"')
        && let Ok(gz_etag) = HeaderValue::from_str(&format!("{stripped}-gzip\""))
    {
        parts.headers.insert(ETAG, gz_etag);
    }

    Response::from_parts(parts, Body::from(compressed))
}

fn should_gzip_mime(ct: &str) -> bool {
    let base = ct.split(';').next().unwrap_or("").trim();
    matches!(
        base,
        "application/wasm"
            | "application/javascript"
            | "application/octet-stream"
            | "application/json"
            | "text/html"
            | "text/css"
            | "text/plain"
            | "image/svg+xml"
    )
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            warn!(error = %err, "failed to install Ctrl+C signal handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(err) => {
                warn!(error = %err, "failed to install SIGTERM signal handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => info!("received SIGINT; draining in-flight requests"),
        () = terminate => info!("received SIGTERM; draining in-flight requests"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header::CONTENT_SECURITY_POLICY;
    use sap_btp_observability::HEADER_CORRELATION_ID;
    use serde_json::Value;
    use tower::ServiceExt as _;

    const SAMPLE_VCAP_WITH_SECRETS: &str = r#"{
      "cloud-logging": [{
        "name": "star-paws-logging",
        "instance_name": "star-paws-logging",
        "label": "cloud-logging",
        "plan": "standard",
        "tags": ["logging"],
        "credentials": {
          "ingest-otlp-endpoint": "ingest.logging.cf.eu10.hana.ondemand.com:443",
          "ingest-otlp-cert": "-----BEGIN CERTIFICATE-----\nCERT\n-----END CERTIFICATE-----",
          "ingest-otlp-key": "-----BEGIN PRIVATE KEY-----\nULTRA_SECRET_OTLP_KEY\n-----END PRIVATE KEY-----",
          "ingest-password": "SUPER_SECRET_LOGGING_PASSWORD"
        }
      }]
    }"#;

    fn make_test_site() -> (tempfile::TempDir, Arc<AppState>) {
        let tmp = tempfile::tempdir().expect("tempdir");
        let static_dir = tmp.path().join("static");
        std::fs::create_dir_all(static_dir.join("pkg")).expect("mkdir pkg");
        std::fs::write(
            tmp.path().join("xs-app.json"),
            include_str!("../../../site/xs-app.json"),
        )
        .expect("write xs-app.json");
        std::fs::write(
            static_dir.join("index.html"),
            "<!doctype html><title>Star Paws</title>",
        )
        .expect("write index.html");
        std::fs::write(static_dir.join("404.html"), "<h1>404 Nebula</h1>").expect("write 404.html");
        // Repetitive WASM-like payload > 512 bytes to exercise gzip + MIME
        let fake_wasm = vec![0x00_u8; 2048];
        std::fs::write(static_dir.join("pkg").join("star_paws_bg.wasm"), fake_wasm)
            .expect("write wasm");

        let env = BtpEnvironment::from_vcap_json(SAMPLE_VCAP_WITH_SECRETS).expect("valid vcap");
        let state = Arc::new(AppState {
            env,
            started_at: Instant::now(),
            site_dir: tmp.path().to_path_buf(),
        });
        (tmp, state)
    }

    #[tokio::test]
    async fn serves_index_wasm_csp_gzip_and_blocks_traversal() {
        let (_tmp, state) = make_test_site();
        let app = build_app(state).expect("build router");

        // 1. Root serves index.html with wasm-unsafe-eval CSP
        let r_root = app
            .clone()
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r_root.status(), StatusCode::OK);
        let csp = r_root
            .headers()
            .get(CONTENT_SECURITY_POLICY)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("'wasm-unsafe-eval'"));

        // 2. .wasm served with application/wasm and gzip compressed when requested
        let r_wasm = app
            .clone()
            .oneshot(
                Request::get("/pkg/star_paws_bg.wasm")
                    .header(ACCEPT_ENCODING, "gzip, br")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_wasm.status(), StatusCode::OK);
        assert_eq!(
            r_wasm.headers().get(CONTENT_TYPE).unwrap(),
            "application/wasm"
        );
        assert_eq!(r_wasm.headers().get(CONTENT_ENCODING).unwrap(), "gzip");

        // 3. Path traversal strictly blocked
        let r_trav = app
            .clone()
            .oneshot(
                Request::get("/../../etc/passwd")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_trav.status(), StatusCode::FORBIDDEN);

        // 4. Readiness check returns 200 OK
        let r_ready = app
            .oneshot(Request::get("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r_ready.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn diagnostics_never_leaks_bound_service_secrets() {
        let (_tmp, state) = make_test_site();
        let app = build_app(state).expect("build router");

        let resp = app
            .oneshot(Request::get("/diagnostics").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(resp.headers().contains_key(HEADER_CORRELATION_ID));

        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let raw = std::str::from_utf8(&body).unwrap();
        for secret in [
            "ULTRA_SECRET_OTLP_KEY",
            "SUPER_SECRET_LOGGING_PASSWORD",
            "BEGIN PRIVATE KEY",
        ] {
            assert!(
                !raw.contains(secret),
                "diagnostics leaked secret material: {secret}"
            );
        }
        let parsed: Value = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed["bound_services_count"], 1);
        assert_eq!(parsed["services"][0]["name"], "star-paws-logging");
    }
}
