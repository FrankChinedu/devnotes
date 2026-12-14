# 01 · `core/src/lib.rs` and `core/src/store.rs`

[← Back to index](README.md)

The `devnotes-core` crate has no GUI code at all, which is why it can be
tested on any machine. These two files define the crate's public surface and
everything to do with **files on disk**.

---

## `core/src/lib.rs`

| Line | Code | What it does |
|---|---|---|
| 1–5 | `//! DevNotes core…` | `//!` is an *inner* doc comment: it documents the crate itself, so it shows on the front page of `cargo doc`. It lists the three modules and their jobs. |
| 6 | | Blank. |
| 7 | `pub mod notebook;` | Declares the module in `src/notebook.rs` and makes it public, so other crates (the app) can use `devnotes_core::notebook::…`. |
| 8 | `pub mod server;` | Same for `src/server.rs`, the HTTP API. |
| 9 | `pub mod store;` | Same for `src/store.rs`, the disk storage. |
| 10 | | Blank. |
| 11 | `pub use notebook::Notebook;` | Re-export: callers can write `devnotes_core::Notebook` instead of `devnotes_core::notebook::Notebook`. |
| 12 | `pub use store::{Note, ProjectNotes, Store, StorageMode};` | Re-exports the four storage types the app uses most. |
| 13 | | Blank. |
| 14 | `/// Default port…` | `///` is an *outer* doc comment and documents the item right below it. |
| 15 | `pub const DEFAULT_PORT: u16 = 47821;` | The port the app listens on. Picked from the unregistered range so it's unlikely to clash with dev servers (3000, 5173, 8080…). `u16` because TCP ports are 0–65535. |
| 16 | `/// Header editor plugins…` | Doc comment. |
| 17 | `pub const TOKEN_HEADER: &str = "x-devnotes-token";` | The HTTP header name that carries the secret. It's lowercase because HTTP/2 requires lowercase header names, and the `http` crate compares header names case-insensitively anyway. `&str` here means `&'static str`: a string baked into the binary. |

---

## `core/src/store.rs`

### Imports (lines 1–5)

| Line | Code | Why it's needed |
|---|---|---|
| 1 | `use serde::{Deserialize, Serialize};` | The derive macros that turn our structs into JSON and back. |
| 2 | `use std::fs;` | File system calls: read, write, rename, create_dir_all. |
| 3 | `use std::io;` | `io::Result` / `io::Error`. Every fallible function in this file returns `io::Result`, so one error type flows through the whole crate. |
| 4 | `use std::path::{Path, PathBuf};` | `Path` is a borrowed path (like `&str`), `PathBuf` is the owned version (like `String`). |
| 5 | `use std::time::{SystemTime, UNIX_EPOCH};` | Used to timestamp notes. |

### Repo file name (lines 7–8)

| Line | Code | What it does |
|---|---|---|
| 7 | doc comment | |
| 8 | `pub const REPO_FILE: &str = ".devnotes.json";` | The name of the in-repo notes file. The leading dot hides it in most file listings, like `.gitignore` or `.env`. |

### `Note`: one reminder (lines 10–20)

| Line | Code | What it does |
|---|---|---|
| 10 | `#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]` | Auto-implements: `Debug` (printing with `{:?}`), `Clone` (`.clone()`), `Serialize`/`Deserialize` (JSON), and `PartialEq` (`==`, used by the tests). |
| 11 | `pub struct Note {` | One sticky-note line item. |
| 12 | `pub id: u64,` | Unique id within its project. The UI uses it to say "toggle note 3". `u64` so it never runs out. |
| 13 | `pub text: String,` | The reminder itself. |
| 14 | `pub done: bool,` | Ticked or not. |
| 15–16 | `pub created_at: u64,` | Seconds since 1970 (Unix time). A plain number keeps the JSON readable and needs no date crate. |
| 17–18 | `#[serde(default, skip_serializing_if = "Option::is_none")]` | Two serde rules for the next field. `default`: if the JSON has no `source`, use `None` instead of failing. `skip_serializing_if`: don't write `"source": null` when there isn't one, which keeps files tidy. |
| 19 | `pub source: Option<String>,` | Optional `"src/main.rs:42"`, set by "Add note for this line" in VS Code. |
| 20 | `}` | |

### `StorageMode`: where a project's notes live (lines 22–29)

| Line | Code | What it does |
|---|---|---|
| 22 | `#[derive(…, Copy, …, Eq)]` | `Copy` means it's passed by value like an integer, with no `.clone()` needed. That's fine for a tiny fieldless enum. `Eq` adds full equality on top of `PartialEq`. |
| 23 | `#[serde(rename_all = "lowercase")]` | In JSON (and to the UI) the variants appear as `"central"` and `"repo"` rather than `"Central"`/`"Repo"`. The JavaScript in `app.js` relies on this. |
| 24 | `pub enum StorageMode {` | |
| 25–26 | `Central,` | Notes in `~/.devnotes/projects/…`, outside the repo. |
| 27–28 | `Repo,` | Notes in `<repo>/.devnotes.json`. |
| 29 | `}` | |

### `ProjectNotes`: everything for one codebase (lines 31–45)

This struct is the content of one JSON file.

| Line | Code | What it does |
|---|---|---|
| 31 | derive | Same set as `Note`, minus `Copy` (it owns Strings and a Vec, so it can't be `Copy`). |
| 32 | `pub struct ProjectNotes {` | |
| 33–35 | `#[serde(default, skip_serializing_if = "String::is_empty")]` | When `root` is empty it isn't written, and when it's missing it reads back as `""`. `save()` empties it for in-repo files (see lines 180–183), so a committed `.devnotes.json` never contains your local path. |
| 36 | `pub root: String,` | The project folder's absolute path, e.g. `/Users/frank/frank/work/waiter`. A `String` instead of a `PathBuf` because it goes straight to JSON and the UI. |
| 37–38 | `pub name: String,` | Folder name shown in the note's header ("waiter"). |
| 39 | `pub notes: Vec<Note>,` | The reminders, in creation order. |
| 40 | `#[serde(default)]` | Older or hand-written files without `next_id` still load (it becomes 0, then gets fixed on line 162). |
| 41 | `pub next_id: u64,` | The id the next new note will get. Ids are never reused, even after deletes. |
| 42–43 | `#[serde(skip, default = "default_mode")]` | `skip` means never read from or written to JSON. When deserializing, serde calls `default_mode()` to fill it. The mode isn't stored because it's a *fact about where the file was found*, worked out on load. |
| 44 | `pub mode: StorageMode,` | |
| 45 | `}` | |

### Helper functions (lines 47–62)

| Line | Code | What it does |
|---|---|---|
| 47–49 | `fn default_mode() -> StorageMode { StorageMode::Central }` | serde needs a *function name* for `default = "…"`, so this tiny function exists just for line 43. |
| 51 | `impl ProjectNotes {` | Methods on `ProjectNotes`. |
| 52 | `pub fn open_count(&self) -> usize {` | How many notes are not done. This drives the "3 open" label, the VS Code badge, and whether the note pops up at all. |
| 53 | `self.notes.iter().filter(\|n\| !n.done).count()` | Walk the notes, keep those where `done` is false, count them. No allocation. |
| 54–55 | `}` | |
| 57 | `pub fn now_secs() -> u64 {` | Current time as Unix seconds. |
| 58 | `SystemTime::now()` | Wall-clock time. |
| 59 | `.duration_since(UNIX_EPOCH)` | Time since 1 Jan 1970. Returns `Err` only if the clock is set before 1970. |
| 60 | `.map(\|d\| d.as_secs())` | Keep whole seconds. |
| 61 | `.unwrap_or(0)` | If the clock is broken, use 0 rather than crash. A wrong timestamp is harmless. |
| 62 | `}` | |

### `project_root`: map any path to its repo (lines 64–81)

This is why opening `repo/src/api` in your editor shows the same note as opening `repo`.

| Line | Code | What it does |
|---|---|---|
| 64–65 | doc comment | |
| 66 | `pub fn project_root(path: &Path) -> io::Result<PathBuf> {` | |
| 67 | `let p = fs::canonicalize(path)?;` | Turn the path into its one true absolute form: resolves `..`, `.` and symlinks. Without this, `~/work/waiter` and `/Users/frank/work/waiter/../waiter` would get different notes. `?` returns early with the error if the path doesn't exist. |
| 68–72 | `let start = if p.is_file() { … } else { p.clone() };` | If we were given a file, start from its parent folder; otherwise start from the folder itself. |
| 69 | `p.parent().map(Path::to_path_buf).unwrap_or(p.clone())` | `parent()` gives `Option<&Path>`. `to_path_buf` makes it owned. The `unwrap_or` fallback is only hit for `/`, which has no parent. |
| 73 | `let mut cur = Some(start.as_path());` | Cursor for walking up the tree. |
| 74 | `while let Some(dir) = cur {` | Loop until we run out of parents. |
| 75 | `if dir.join(".git").exists() {` | A `.git` entry marks a repo root. It's usually a folder, but a *file* in git worktrees and submodules; `exists()` accepts both. |
| 76 | `return Ok(dir.to_path_buf());` | Found it. |
| 77 | `}` | |
| 78 | `cur = dir.parent();` | Go up one level. `parent()` of `/` is `None`, which ends the loop. |
| 79 | `}` | |
| 80 | `Ok(start)` | Not inside a git repo: the folder itself is the project. |
| 81 | `}` | |

### `fnv1a`: a stable hash (lines 83–91)

| Line | Code | What it does |
|---|---|---|
| 83 | doc comment | Why not `std::collections::hash_map::DefaultHasher`? Its output may change between Rust versions, and then every central file name would change and your notes would seem to disappear. FNV-1a is a fixed, published algorithm. |
| 84 | `fn fnv1a(s: &str) -> u64 {` | |
| 85 | `let mut h: u64 = 0xcbf29ce484222325;` | The standard FNV-1a 64-bit "offset basis" starting value. |
| 86 | `for b in s.as_bytes() {` | Process the path one byte at a time. |
| 87 | `h ^= *b as u64;` | XOR the byte in. |
| 88 | `h = h.wrapping_mul(0x100000001b3);` | Multiply by the FNV prime. `wrapping_mul` means overflow wraps around instead of panicking in debug builds. Overflow is expected here; it's how the hash mixes bits. |
| 89–91 | `} h }` | Return the hash. |

### `sanitize`: a safe file-name prefix (lines 93–100)

| Line | Code | What it does |
|---|---|---|
| 93 | `fn sanitize(name: &str) -> String {` | Makes the folder name safe to use in a file name. |
| 94–95 | `let s: String = name.chars()` | Go character by character. |
| 96 | `.map(\|c\| if c.is_ascii_alphanumeric() \|\| c == '-' \|\| c == '_' { c } else { '_' })` | Keep letters, digits, `-`, `_`; replace everything else (spaces, `/`, emoji…) with `_`. |
| 97 | `.take(40)` | Cap at 40 characters so file names stay short. |
| 98 | `.collect();` | Build the `String`. |
| 99 | `if s.is_empty() { "project".into() } else { s }` | Fallback name if nothing survived. |
| 100 | `}` | |

The name is only there so *you* can recognise files in `~/.devnotes/projects/`.
The hash is what makes them unique: two different repos both called `api`
get `api-<hash1>.json` and `api-<hash2>.json`.

### `Store`: the on-disk store (lines 102–232)

| Line | Code | What it does |
|---|---|---|
| 102 | `#[derive(Debug, Clone)]` | `Clone` is cheap: it's just one `PathBuf`. |
| 103–105 | `pub struct Store { base: PathBuf }` | The store only remembers its base folder, normally `~/.devnotes`. The field is private, so callers go through methods. |
| 107 | `impl Store {` | |
| 108–109 | `pub fn default_location() -> io::Result<Self> {` | The constructor the real app uses. |
| 110–111 | `let home = dirs::home_dir().ok_or_else(…)?;` | `dirs::home_dir()` finds the home folder portably (`/Users/frank` on macOS). It returns `Option`; `ok_or_else` turns `None` into an `io::Error`, and `?` returns it. |
| 112 | `Self::new(home.join(".devnotes"))` | |
| 113 | `}` | |
| 115 | `pub fn new(base: impl Into<PathBuf>) -> io::Result<Self> {` | `impl Into<PathBuf>` accepts a `PathBuf`, `&Path`, `String` or `&str`. Tests use this with temporary folders. |
| 116 | `let base = base.into();` | Convert to `PathBuf`. |
| 117 | `fs::create_dir_all(base.join("projects"))?;` | Make `~/.devnotes/projects/` (and `~/.devnotes`) if they don't exist. Does nothing if they do. |
| 118 | `Ok(Self { base })` | Field-init shorthand for `Self { base: base }`. |
| 119 | `}` | |
| 121–123 | `pub fn base(&self) -> &Path { &self.base }` | Read-only access to the folder. The tray's "Reveal notes folder" uses it. `&PathBuf` turns into `&Path` automatically (deref coercion). |
| 125 | `fn central_path(&self, root: &Path) -> PathBuf {` | Where a project's notes go in central mode. |
| 126 | `let root_s = root.to_string_lossy();` | Path → text for hashing. "Lossy" replaces invalid UTF-8 with `�`, which only matters for very unusual path names. |
| 127 | `let name = root.file_name()…unwrap_or_default();` | The last path component (`waiter`), or `""` for `/`. |
| 128–130 | `self.base.join("projects").join(format!("{}-{:016x}.json", …))` | Builds e.g. `~/.devnotes/projects/waiter-5e6599791ab06eb4.json`. `{:016x}` prints the hash as 16 hex digits, zero-padded. |
| 131 | `}` | |
| 133–135 | `fn repo_path(root: &Path) -> PathBuf { root.join(REPO_FILE) }` | Where notes go in repo mode. It has no `&self` because it doesn't depend on the store's base folder. |

#### `load` (lines 137–166)

| Line | Code | What it does |
|---|---|---|
| 137–138 | doc comment | |
| 139 | `pub fn load(&self, path: &Path) -> io::Result<ProjectNotes> {` | Any path inside a project → that project's notes. |
| 140 | `let root = project_root(path)?;` | Find the repo root (above). |
| 141–144 | `let name = root.file_name()…unwrap_or_else(\|\| root.to_string_lossy().into_owned());` | Display name; for `/` fall back to the full path. `unwrap_or_else` takes a closure so the fallback string is only built if needed. |
| 145–149 | `let (file, mode) = if Self::repo_path(&root).exists() { … } else { … };` | **The in-repo file wins.** If `.devnotes.json` exists in the repo, use it and mark the mode `Repo`; otherwise use the central path. So a teammate who clones a repo with a committed notes file sees those notes straight away. |
| 150–153 | `let mut pn = if file.exists() { … serde_json::from_str::<ProjectNotes>(&data).map_err(…)? }` | Read and parse. A parse error is turned into an `io::Error` of kind `InvalidData`, with the file path in the message, so a hand-edited typo tells you which file is broken. |
| 154–156 | `else { ProjectNotes { … next_id: 1, mode } }` | No file yet: start with an empty note list. Nothing is written until the first note is added, so merely opening a project leaves no files behind. |
| 157–160 | `pn.root = …; pn.name = name; pn.mode = mode;` | Always overwrite these with what's true *now*. If you moved the repo, or the file came from a teammate (whose repo file has no `root`), they get corrected here. |
| 161 | `let max_id = pn.notes.iter().map(\|n\| n.id).max().unwrap_or(0);` | Highest id in the file. |
| 162–164 | `if pn.next_id <= max_id { pn.next_id = max_id + 1; }` | Self-heal: if someone hand-edited the file or merged a teammate's changes, make sure new ids can't collide with existing ones. |
| 165 | `Ok(pn)` | |
| 166 | `}` | |

#### `file_for`, `save`, `set_mode` (lines 168–204)

| Line | Code | What it does |
|---|---|---|
| 168 | `fn file_for(&self, pn: &ProjectNotes) -> PathBuf {` | Which file this `ProjectNotes` belongs in. |
| 169 | `let root = Path::new(&pn.root);` | `&String` → `&Path` with no allocation. |
| 170–173 | `match pn.mode { Repo => …, Central => … }` | Pick by mode. `match` must cover every variant, so adding a third mode later forces you to handle it here. |
| 174 | `}` | |
| 176 | doc comment | |
| 177 | `pub fn save(&self, pn: &ProjectNotes) -> io::Result<()> {` | |
| 178 | `let file = self.file_for(pn);` | Target file. |
| 179 | `let tmp = file.with_extension("json.tmp");` | `foo.json` → `foo.json.tmp`. |
| 180–183 | `if pn.mode == StorageMode::Repo { let mut portable = pn.clone(); portable.root.clear(); … }` | For in-repo files, serialise a copy with `root` emptied, so (thanks to line 35) the field is left out entirely. Your machine's path never ends up in git. |
| 184–186 | `else { serde_json::to_string_pretty(pn) }` | Central files keep `root`, which makes them readable if you browse `~/.devnotes`. `to_string_pretty` gives indented JSON, friendly for diffs and hand edits. |
| 187 | `.map_err(io::Error::other)?;` | Convert the serde error into an `io::Error`. `io::Error::other` is a function, so it can be passed directly instead of writing a closure. |
| 188 | `fs::write(&tmp, data + "\n")?;` | Write to the temp file. The trailing newline keeps git and editors happy. |
| 189 | `fs::rename(&tmp, &file)` | **Atomic replace.** On the same disk, a rename either fully happens or doesn't, so a crash mid-save can never leave a half-written notes file. This is the last expression, so its `io::Result<()>` is returned. |
| 190 | `}` | |
| 192 | doc comment | |
| 193 | `pub fn set_mode(&self, pn: &mut ProjectNotes, mode: StorageMode) -> io::Result<()> {` | Called by the 🗂/📌 button. `&mut` because it changes `pn.mode`. |
| 194–196 | `if pn.mode == mode { return Ok(()); }` | Already there: nothing to do. |
| 197 | `let old = self.file_for(pn);` | Remember the *current* file before switching. |
| 198 | `pn.mode = mode;` | Switch. |
| 199 | `self.save(pn)?;` | Write to the new location **first**… |
| 200–202 | `if old.exists() { fs::remove_file(old)?; }` | …then delete the old file. If saving had failed, `?` would have returned before the delete, so notes are never lost. |
| 203–204 | `Ok(()) }` | |

#### `token` and `write_port` (lines 206–232)

| Line | Code | What it does |
|---|---|---|
| 206–207 | doc comment | |
| 208 | `pub fn token(&self) -> io::Result<String> {` | Returns the shared secret, creating it on first run. |
| 209 | `let path = self.base.join("token");` | `~/.devnotes/token`. |
| 210 | `if let Ok(t) = fs::read_to_string(&path) {` | Try to read an existing token. |
| 211 | `let t = t.trim().to_string();` | Strip a trailing newline in case someone edited the file. |
| 212–214 | `if t.len() >= 32 { return Ok(t); }` | Only accept it if it looks like a real token. An empty or truncated file falls through and gets regenerated. |
| 215 | `}` | |
| 216 | `let mut bytes = [0u8; 24];` | 24 random bytes = 192 bits, far beyond guessable. |
| 217 | `getrandom::fill(&mut bytes).map_err(…)?;` | Fill them from the OS's secure random source (on macOS, the kernel's CSPRNG). |
| 218 | `let token: String = bytes.iter().map(\|b\| format!("{b:02x}")).collect();` | Each byte → two hex characters, so 48 characters in total. Hex is safe to put in an HTTP header and a file. |
| 219 | `fs::write(&path, &token)?;` | Save it. |
| 220–224 | `#[cfg(unix)] { … set_permissions(…, from_mode(0o600)) }` | On macOS and Linux only (the block isn't compiled on Windows), make the file readable and writable by you alone. Other user accounts on the machine can't read your token. `PermissionsExt` is a Unix-only trait that adds `from_mode`. |
| 225–226 | `Ok(token) }` | |
| 228 | doc comment | |
| 229–231 | `pub fn write_port(&self, port: u16) -> io::Result<()> { fs::write(self.base.join("port"), …) }` | Writes the port to `~/.devnotes/port`. The CLI reads it, so if you ever run the app with `DEVNOTES_PORT=…`, the CLI follows automatically. |
| 232 | `}` | End of `impl Store`. |
