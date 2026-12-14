# 03 · `core/src/server.rs` and `core/examples/headless.rs`

[← Back to index](README.md)

This is the "socket" that editor plugins plug into. It's a tiny HTTP server
built on **axum** (an HTTP framework) on top of **tokio** (the async runtime),
listening only on `127.0.0.1`, so nothing outside your Mac can reach it.

The server doesn't know about windows or the GUI. When something happens, it
calls a `Hooks` trait, and the app (file 04) implements that trait to show or
hide the note. That split is what lets the whole server be tested without a
GUI.

---

### Module doc (lines 1–12)

| Line | What it says |
|---|---|
| 1–5 | All routes except `/health` need the token header. A second benefit of the header: browsers aren't allowed to send a custom header to another site without first asking permission with an `OPTIONS` "preflight" request. We never answer preflights, so a malicious web page can't call this API even though it's on localhost. |
| 7–12 | A summary table of the four routes. |

### Imports (lines 14–26)

| Line | Code | Why |
|---|---|---|
| 14 | `use crate::{Notebook, ProjectNotes, TOKEN_HEADER};` | From file 02 and lib.rs. |
| 15–22 | `use axum::{ … };` | `Query`, `State` and `Request` are *extractors*: function arguments that axum fills in from the request. `StatusCode` is HTTP status codes. `middleware`/`Next` are for the auth check. `IntoResponse`/`Response` turn our values into HTTP responses. `get`/`post` declare routes. `Json` both parses JSON bodies and produces JSON responses. `Router` maps paths to handlers. |
| 23 | `use serde::{Deserialize, Serialize};` | For the request and response structs. |
| 24 | `use std::path::PathBuf;` | Request paths become real `PathBuf`s. |
| 25 | `use std::sync::Arc;` | Shared ownership across the server's tasks. |
| 26 | `use tokio::net::TcpListener;` | The async socket. |

### `Hooks`: callbacks into the GUI (lines 28–34)

| Line | Code | What it does |
|---|---|---|
| 28 | doc comment | |
| 29 | `pub trait Hooks: Send + Sync + 'static {` | Anything that wants to hear about API events implements this. The bounds are required because the server calls it from many threads: `Send` (can move between threads), `Sync` (can be used from several threads at once), `'static` (holds no short-lived borrows). |
| 30–31 | `fn project_opened(&self, notes: &ProjectNotes, editor: Option<&str>);` | Called after `POST /open`. `editor` is e.g. `"Visual Studio Code"`. It isn't used for decisions yet, but it's there for future per-editor behaviour. |
| 32–33 | `fn notes_changed(&self, notes: &ProjectNotes);` | Called after a note is added through the API. |
| 34 | `}` | |

### Shared state and request shapes (lines 36–59)

| Line | Code | What it does |
|---|---|---|
| 36 | `#[derive(Clone)]` | axum clones the state for every request. That's cheap here: each field is an `Arc`, so cloning just bumps a counter. |
| 37 | `struct AppState {` | What every handler can see. |
| 38 | `nb: Arc<Notebook>,` | The one shared notebook. |
| 39 | `hooks: Arc<dyn Hooks>,` | `dyn Hooks` = "some type that implements Hooks", decided at runtime. That's the real app in production and a recorder in tests. |
| 40 | `token: Arc<String>,` | The secret to compare against. |
| 41 | `}` | |
| 43–47 | `struct OpenReq { path: PathBuf, editor: Option<String> }` | Body of `POST /open`. `Deserialize` lets `Json<OpenReq>` parse it. A missing `editor` becomes `None`; a missing `path` makes axum reject the request with **422** before our code runs. |
| 49–54 | `struct AddReq { path: Option<PathBuf>, text: String, source: Option<String> }` | Body of `POST /notes`. `path` is optional: without it the note goes to the current project. |
| 56–59 | `struct PathQuery { path: PathBuf }` | The `?path=…` in `GET /notes`. |

### `Summary`: the short reply (lines 61–74)

| Line | Code | What it does |
|---|---|---|
| 61 | doc comment | |
| 62 | `#[derive(Serialize, Deserialize, Debug, PartialEq)]` | `Serialize` to send it. The others are for tests and possible future Rust clients. |
| 63–68 | `pub struct Summary { name, root, open, total }` | Just enough for VS Code's status-bar badge (`📝 3`), so the full note list isn't sent on every window focus. |
| 70 | `impl From<&ProjectNotes> for Summary {` | Lets you write `Summary::from(&pn)`. |
| 71–73 | `fn from(p) -> Self { Summary { name: p.name.clone(), root: …, open: p.open_count(), total: p.notes.len() } }` | Copy the name and root, count open and total notes. |
| 74 | `}` | |

### `ApiError`: errors → HTTP responses (lines 76–93)

| Line | Code | What it does |
|---|---|---|
| 76 | `struct ApiError(StatusCode, String);` | A tuple struct: a status plus a message. |
| 78 | `impl From<std::io::Error> for ApiError {` | This is what lets handlers use `?` on `io::Result` values: Rust calls `From` to convert the error automatically. |
| 80–84 | `let code = match e.kind() { NotFound => 404, InvalidInput => 400, _ => 500 };` | Map the error *kinds* chosen in files 01 and 02 to HTTP codes. A path that doesn't exist (from `canonicalize`) or a missing note → **404**; empty note text → **400**; anything else (disk full, permissions) → **500**. |
| 85 | `ApiError(code, e.to_string())` | Keep the human-readable message. |
| 86–87 | `} }` | |
| 89 | `impl IntoResponse for ApiError {` | Teaches axum how to send an `ApiError`. |
| 90–92 | `(self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()` | A `(status, body)` tuple is itself a response in axum. The body is `{"error":"…"}`; the VS Code plugin reads `data.error` to show it. |
| 93 | `}` | |

### `auth`: the token check (lines 95–109)

| Line | Code | What it does |
|---|---|---|
| 95 | `async fn auth(State(st): State<AppState>, req: Request, next: Next) -> Response {` | axum *middleware*: it runs before the real handler. `State(st)` destructures the state wrapper. `next` is "the rest of the chain". |
| 96–98 | `let ok = req.headers().get(TOKEN_HEADER)` | Look up `x-devnotes-token`. It returns `Option`: `None` if the header is absent. |
| 99 | `.and_then(\|v\| v.to_str().ok())` | Header values are bytes; turn them into `&str`. Non-text → `None`. |
| 100 | `.is_some_and(\|v\| constant_time_eq(v.as_bytes(), st.token.as_bytes()));` | True only if present **and** equal to our token. |
| 101–103 | `if !ok { return ApiError(StatusCode::UNAUTHORIZED, …).into_response(); }` | Wrong or missing → **401**, and the handler never runs. |
| 104 | `next.run(req).await` | Correct → pass the request on to the real handler and return its response. |
| 105 | `}` | |
| 107 | `fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {` | Compare two byte strings **without stopping at the first difference**. |
| 108 | `a.len() == b.len() && a.iter().zip(b).fold(0u8, \|acc, (x, y)\| acc \| (x ^ y)) == 0` | `x ^ y` is 0 when two bytes match. OR-ing every result together gives 0 only if *all* bytes matched. Because every byte is always checked, the time taken doesn't reveal how much of a guess was right. That's a "timing attack" defence: mostly belt-and-braces on localhost, but it costs nothing. |
| 109 | `}` | |

### The handlers (lines 111–135)

| Line | Code | What it does |
|---|---|---|
| 111 | `async fn health() -> Json<serde_json::Value> {` | No token needed. Lets plugins check "is the app running?" |
| 112 | `Json(json!({ "ok": true, "app": "devnotes", "version": env!("CARGO_PKG_VERSION") }))` | `env!` reads the crate version from `Cargo.toml` **at compile time**. |
| 113 | `}` | |
| 115 | `async fn open(State(st): State<AppState>, Json(req): Json<OpenReq>) -> Result<Json<Summary>, ApiError> {` | `POST /open`. Returns either JSON or an `ApiError`. |
| 116 | `let nb = st.nb.clone();` | Clone the `Arc` so it can move into the next closure. |
| 117 | `let pn = tokio::task::spawn_blocking(move \|\| nb.open(&req.path).map(\|p\| (p, req.editor)))` | `Notebook::open` does ordinary *blocking* file I/O. Running that directly in an async function would stall tokio's worker thread, so `spawn_blocking` runs it on a thread pool meant for blocking work. `move` hands `nb` and `req` to that thread. `.map(…)` bundles the editor name with the result so both come back together. |
| 118 | `.await` | Wait for the background thread. |
| 119 | `.map_err(…)??;` | Two `?`s. The **first** handles "the background thread itself panicked" (a `JoinError`, mapped to 500). The **second** handles the `io::Error` from `open`, converted by `From` above. |
| 120 | `st.hooks.project_opened(&pn.0, pn.1.as_deref());` | Tell the GUI. `pn.0` is the notes and `pn.1` is the editor; `as_deref` turns `Option<String>` into `Option<&str>`. |
| 121 | `Ok(Json(Summary::from(&pn.0)))` | Reply with the counts. |
| 122 | `}` | |
| 124 | `async fn list(State(st), Query(q): Query<PathQuery>) -> Result<Json<ProjectNotes>, ApiError> {` | `GET /notes?path=…`, used by VS Code's "Show notes" list. |
| 125 | `Ok(Json(st.nb.store().load(&q.path)?))` | Reads straight from the store **without** making that project current, so looking doesn't move the window. (It does a small blocking read on the async thread. That's acceptable for one small file, but it could use `spawn_blocking` like the others.) |
| 126 | `}` | |
| 128–135 | `async fn add(…)` | `POST /notes`. Same pattern as `open`: run `Notebook::add` on a blocking thread, then call `notes_changed` so the GUI can refresh and show the new note, then reply with the counts. `req.path.as_deref()` turns `Option<PathBuf>` into `Option<&Path>`. |

### Wiring it together (lines 137–154)

| Line | Code | What it does |
|---|---|---|
| 137 | `pub fn router(nb, hooks, token: String) -> Router {` | Builds the route table. Public, so tests can use it. |
| 138 | `let st = AppState { nb, hooks, token: Arc::new(token) };` | |
| 139 | `let protected = Router::new()` | Routes that need the token… |
| 140 | `.route("/open", post(open))` | `POST /open` → `open`. |
| 141 | `.route("/notes", get(list).post(add))` | Same path, two methods. |
| 142 | `.route_layer(middleware::from_fn_with_state(st.clone(), auth));` | Wrap **only these routes** in `auth`. `route_layer` (rather than `layer`) means unknown paths still give a normal 404 rather than a 401. |
| 143 | `Router::new().route("/health", get(health)).merge(protected).with_state(st)` | Add the public `/health`, merge in the protected routes, and attach the state. |
| 144 | `}` | |
| 146–147 | doc comment | |
| 148–150 | `pub async fn bind(port: u16) -> io::Result<TcpListener> { TcpListener::bind(("127.0.0.1", port)).await }` | Opens the socket on **loopback only**. Binding is kept separate from serving so the caller knows straight away whether the port is free, and tests can pass `0` to get a random free port. |
| 152–154 | `pub async fn serve(listener, nb, hooks, token) -> io::Result<()> { axum::serve(listener, router(…)).await }` | Runs forever, handling requests. Returns only on a fatal error. |

---

## Tests (lines 156–228)

| Lines | What |
|---|---|
| 156–160 | `#[cfg(test)] mod tests`, imports, plus `Mutex`. |
| 162–171 | `struct Rec(Mutex<Vec<String>>)`: a fake `Hooks` that **records** every call as a string such as `"open:myapi:vscode"`, so the test can check the GUI would have been told the right things. |
| 173–180 | `async fn raw(port, req)`: sends a hand-written HTTP request over a raw TCP socket and reads the whole reply. Writing raw HTTP means the tests need no HTTP client library and can send *exactly* the headers we want (or leave them out). |
| 182–189 | `fn post(path, token, body)`: builds a raw `POST` request, with or without the token header. |
| 190–227 | `api_roundtrip_and_auth`, the end-to-end test. It starts a real server on a random port, then checks that `/health` → 200; `/open` with no token → **401**; with a wrong token → **401**; with the right token → 200 and `"open":0`; adding a note → `"open":1` with the `source` stored; adding blank text → **400**; and that the hooks were called in the right order (`open`, then `changed`). |

---

## `core/examples/headless.rs`

A debugging tool: the same server **without the GUI**, printing what plugins
send. Run it with `cargo run -p devnotes-core --example headless` (quit the
app first, since they use the same port).

| Line | Code | What it does |
|---|---|---|
| 1–2 | `//! …` | How to run it. |
| 3 | `use devnotes_core::{…};` | Used exactly as the app uses the crate, from outside. |
| 4 | `use std::sync::Arc;` | |
| 6 | `struct Log;` | A `Hooks` implementation with no data. |
| 7 | `impl server::Hooks for Log {` | |
| 8–10 | `fn project_opened(…) { println!("open  {} ({} open) from {}", …) }` | Print each open: path, open count, editor. |
| 11–13 | `fn notes_changed(…) { println!("notes {}: {:?}", …) }` | Print the list of note texts. `collect::<Vec<_>>()` builds a `Vec<&String>`, and `{:?}` prints it as `["a", "b"]`. |
| 14 | `}` | |
| 16 | `#[tokio::main]` | Macro that creates a tokio runtime and runs the async `main` on it. |
| 17 | `async fn main() -> std::io::Result<()> {` | Returning `Result` from `main` makes `?` work, and errors are printed on exit. |
| 18–21 | `let store = match std::env::var("DEVNOTES_HOME") { Ok(d) => Store::new(d)?, Err(_) => Store::default_location()? };` | Use a custom folder if `DEVNOTES_HOME` is set, so you can experiment without touching your real notes. |
| 22 | `let token = store.token()?;` | Same token file the plugins read. |
| 23 | `let port = std::env::var("DEVNOTES_PORT").ok().and_then(\|p\| p.parse().ok()).unwrap_or(DEFAULT_PORT);` | Port from the env var if it's set and valid, otherwise 47821. |
| 24 | `let l = server::bind(port).await?;` | Fails right away if the port is taken. |
| 25 | `store.write_port(port)?;` | So the CLI finds it. |
| 26 | `println!("listening on 127.0.0.1:{port}");` | `{port}` is inline format-args syntax. |
| 27 | `server::serve(l, Arc::new(Notebook::new(store)), Arc::new(Log), token).await` | Run forever. |
| 28 | `}` | |
