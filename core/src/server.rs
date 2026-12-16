//! Localhost API for editor plugins.
//!
//! All routes except `/health` need the `x-devnotes-token` header, whose
//! value is in `~/.devnotes/token`. A custom header also forces browsers into
//! a CORS preflight we never answer, so web pages can't poke the API.
//!
//! | Method | Path      | Body                                   |
//! |--------|-----------|----------------------------------------|
//! | GET    | /health   | –                                      |
//! | POST   | /open     | `{ "path": "...", "editor": "vscode" }`|
//! | POST   | /blur     | – (the editor window lost focus)       |
//! | GET    | /notes    | `?path=...`                            |
//! | POST   | /notes    | `{ "path": "...", "text": "...", "source": "file:line" }` |

use crate::{Notebook, ProjectNotes, TOKEN_HEADER};
use axum::{
    extract::{Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;

/// Callbacks into the GUI.
pub trait Hooks: Send + Sync + 'static {
    /// An editor focused/opened this project.
    fn project_opened(&self, notes: &ProjectNotes, editor: Option<&str>);
    /// Notes for a project changed through the API.
    fn notes_changed(&self, notes: &ProjectNotes);
    /// An editor window lost focus (the user switched to another app or
    /// another editor window; a following `/open` means the latter).
    fn editor_blurred(&self) {}
}

#[derive(Clone)]
struct AppState {
    nb: Arc<Notebook>,
    hooks: Arc<dyn Hooks>,
    token: Arc<String>,
}

#[derive(Deserialize)]
struct OpenReq {
    path: PathBuf,
    editor: Option<String>,
}

#[derive(Deserialize)]
struct AddReq {
    path: Option<PathBuf>,
    text: String,
    source: Option<String>,
}

#[derive(Deserialize)]
struct PathQuery {
    path: PathBuf,
}

/// What plugins need for a status-bar badge.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Summary {
    pub name: String,
    pub root: String,
    pub open: usize,
    pub total: usize,
}

impl From<&ProjectNotes> for Summary {
    fn from(p: &ProjectNotes) -> Self {
        Summary { name: p.name.clone(), root: p.root.clone(), open: p.open_count(), total: p.notes.len() }
    }
}

struct ApiError(StatusCode, String);

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        let code = match e.kind() {
            std::io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
            std::io::ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(code, e.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

async fn auth(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| constant_time_eq(v.as_bytes(), st.token.as_bytes()));
    if !ok {
        return ApiError(StatusCode::UNAUTHORIZED, "missing or bad token".into()).into_response();
    }
    next.run(req).await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true, "app": "devnotes", "version": env!("CARGO_PKG_VERSION") }))
}

async fn open(State(st): State<AppState>, Json(req): Json<OpenReq>) -> Result<Json<Summary>, ApiError> {
    let nb = st.nb.clone();
    let pn = tokio::task::spawn_blocking(move || nb.open(&req.path).map(|p| (p, req.editor)))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    st.hooks.project_opened(&pn.0, pn.1.as_deref());
    Ok(Json(Summary::from(&pn.0)))
}

async fn blur(State(st): State<AppState>) -> StatusCode {
    st.hooks.editor_blurred();
    StatusCode::NO_CONTENT
}

async fn list(State(st): State<AppState>, Query(q): Query<PathQuery>) -> Result<Json<ProjectNotes>, ApiError> {
    Ok(Json(st.nb.store().load(&q.path)?))
}

async fn add(State(st): State<AppState>, Json(req): Json<AddReq>) -> Result<Json<Summary>, ApiError> {
    let nb = st.nb.clone();
    let pn = tokio::task::spawn_blocking(move || nb.add(req.path.as_deref(), &req.text, req.source))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    st.hooks.notes_changed(&pn);
    Ok(Json(Summary::from(&pn)))
}

pub fn router(nb: Arc<Notebook>, hooks: Arc<dyn Hooks>, token: String) -> Router {
    let st = AppState { nb, hooks, token: Arc::new(token) };
    let protected = Router::new()
        .route("/open", post(open))
        .route("/blur", post(blur))
        .route("/notes", get(list).post(add))
        .route_layer(middleware::from_fn_with_state(st.clone(), auth));
    Router::new().route("/health", get(health)).merge(protected).with_state(st)
}

/// Bind on 127.0.0.1:`port` (0 = any free port). Returns the listener so the
/// caller can learn the real port before serving.
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port)).await
}

pub async fn serve(listener: TcpListener, nb: Arc<Notebook>, hooks: Arc<dyn Hooks>, token: String) -> std::io::Result<()> {
    axum::serve(listener, router(nb, hooks, token)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Rec(Mutex<Vec<String>>);
    impl Hooks for Rec {
        fn project_opened(&self, n: &ProjectNotes, e: Option<&str>) {
            self.0.lock().unwrap().push(format!("open:{}:{}", n.name, e.unwrap_or("-")));
        }
        fn notes_changed(&self, n: &ProjectNotes) {
            self.0.lock().unwrap().push(format!("changed:{}", n.notes.len()));
        }
        fn editor_blurred(&self) {
            self.0.lock().unwrap().push("blur".into());
        }
    }

    async fn raw(port: u16, req: String) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(req.as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    fn post(path: &str, token: Option<&str>, body: &str) -> String {
        let t = token.map(|t| format!("x-devnotes-token: {t}\r\n")).unwrap_or_default();
        format!(
            "POST {path} HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-type: application/json\r\n{t}content-length: {}\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn api_roundtrip_and_auth() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let store = Store::new(home.path()).unwrap();
        let token = store.token().unwrap();
        let nb = Arc::new(Notebook::new(store));
        let rec = Arc::new(Rec::default());
        let l = bind(0).await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(serve(l, nb.clone(), rec.clone(), token.clone()));

        let r = raw(port, "GET /health HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n".into()).await;
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");

        let rp = repo.path().to_string_lossy().replace('\\', "\\\\");
        let open_body = format!(r#"{{"path":"{rp}","editor":"vscode"}}"#);
        let r = raw(port, post("/open", None, &open_body)).await;
        assert!(r.starts_with("HTTP/1.1 401"), "{r}");
        let r = raw(port, post("/open", Some("wrong"), &open_body)).await;
        assert!(r.starts_with("HTTP/1.1 401"), "{r}");

        let r = raw(port, post("/open", Some(&token), &open_body)).await;
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(r.contains(r#""open":0"#), "{r}");

        let add_body = format!(r#"{{"path":"{rp}","text":"remember prod template","source":"a.rs:3"}}"#);
        let r = raw(port, post("/notes", Some(&token), &add_body)).await;
        assert!(r.contains(r#""open":1"#), "{r}");
        assert_eq!(nb.current().unwrap().notes[0].source.as_deref(), Some("a.rs:3"));

        let r = raw(port, post("/notes", Some(&token), r#"{"text":"   "}"#)).await;
        assert!(r.starts_with("HTTP/1.1 400"), "{r}");

        let r = raw(port, post("/blur", None, "")).await;
        assert!(r.starts_with("HTTP/1.1 401"), "{r}");
        let r = raw(port, post("/blur", Some(&token), "")).await;
        assert!(r.starts_with("HTTP/1.1 204"), "{r}");

        let log = rec.0.lock().unwrap().clone();
        let name = repo.path().file_name().unwrap().to_string_lossy();
        assert_eq!(log, vec![format!("open:{name}:vscode"), "changed:1".to_string(), "blur".to_string()]);
    }
}
