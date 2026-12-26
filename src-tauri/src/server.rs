use crate::service::Service;
use axum::{
    body::Body,
    extract::{ws::WebSocketUpgrade, DefaultBodyLimit, Request, State},
    http::{header, HeaderMap, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

static ASSETS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../dist");

pub struct Server {
    pub service: Arc<Service>,
    pub token: String,
    pub origin: String,
    clients: AtomicUsize,
    disconnected: Mutex<Instant>,
    pub shutdown: Notify,
}
impl Server {
    pub fn new(service: Arc<Service>, port: u16) -> Arc<Self> {
        Arc::new(Self {
            service,
            token: format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            ),
            origin: format!("http://127.0.0.1:{port}"),
            clients: AtomicUsize::new(0),
            disconnected: Mutex::new(Instant::now()),
            shutdown: Notify::new(),
        })
    }
    pub fn url(&self) -> String {
        format!("{}/#session={}", self.origin, self.token)
    }
    pub fn router(self: &Arc<Self>) -> Router {
        Router::new()
            .route("/api", post(rpc))
            .route("/session", get(session))
            .fallback(get(asset))
            .layer(DefaultBodyLimit::max(100_000_000))
            .layer(middleware::from_fn_with_state(self.clone(), guard))
            .with_state(self.clone())
    }
    pub async fn expire(self: Arc<Self>, grace: Duration) {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if self.clients.load(Ordering::SeqCst) == 0
                && self.disconnected.lock().is_ok_and(|t| t.elapsed() >= grace)
            {
                self.shutdown.notify_one();
                break;
            }
        }
    }
}

async fn guard(State(server): State<Arc<Server>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let expected = server.origin.trim_start_matches("http://");
    if headers.get(header::HOST).and_then(|h| h.to_str().ok()) != Some(expected) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers
        .get(header::ORIGIN)
        .is_some_and(|h| h.to_str().ok() != Some(server.origin.as_str()))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if matches!(request.uri().path(), "/api" | "/session") {
        let bearer = format!("Bearer {}", server.token);
        let authorized = headers
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            == Some(bearer.as_str());
        let websocket = request.uri().path() == "/session"
            && headers
                .get("sec-websocket-protocol")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|p| p.split(',').any(|p| p.trim() == server.token));
        if !authorized && !websocket {
            return StatusCode::UNAUTHORIZED.into_response();
        }
    }
    if headers
        .get(header::CONTENT_LENGTH)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.parse::<u64>().ok())
        .is_some_and(|length| length > 100_000_000)
    {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src data:; connect-src 'self' ws://127.0.0.1:*; frame-src 'self' about:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
}

#[derive(Deserialize)]
struct Rpc {
    command: String,
    #[serde(default)]
    args: Value,
}
async fn rpc(State(server): State<Arc<Server>>, Json(request): Json<Rpc>) -> Json<Value> {
    if request.command == "shutdown" {
        let server = server.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            server.shutdown.notify_one();
        });
        return Json(json!({"ok":true,"value":null}));
    }
    match server
        .service
        .clone()
        .invoke(&request.command, request.args)
        .await
    {
        Ok(value) => Json(json!({"ok":true,"value":value})),
        Err(error) => Json(json!({"ok":false,"error":error})),
    }
}

struct Lease(Arc<Server>);
impl Drop for Lease {
    fn drop(&mut self) {
        self.0.clients.store(0, Ordering::SeqCst);
        if let Ok(mut time) = self.0.disconnected.lock() {
            *time = Instant::now();
        }
    }
}
async fn session(
    State(server): State<Arc<Server>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(server.origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if server
        .clients
        .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return StatusCode::CONFLICT.into_response();
    }
    let lease = Lease(server);
    ws.protocols(["frontbook"])
        .on_upgrade(move |mut socket| async move {
            let _lease = lease;
            while let Some(Ok(message)) = socket.recv().await {
                if matches!(message, axum::extract::ws::Message::Close(_)) {
                    break;
                }
            }
        })
        .into_response()
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(file) = ASSETS.get_file(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let content_type = match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(file.contents().to_vec()))
        .unwrap()
}
