# 07 · `scripts/devnotes` (CLI) and the build/config files

[← Back to index](README.md)

---

## `scripts/devnotes`: the CLI

A bash script for terminals and for any editor that can run a command
(Neovim autocmds, JetBrains External Tools, Zed tasks, a zsh `cd` hook). It
makes the same HTTP calls as the VS Code plugin, using `curl`.

| Line | Code | What it does |
|---|---|---|
| 1 | `#!/usr/bin/env bash` | Run with whichever `bash` is first on your `PATH`. |
| 2–8 | `# …` | Usage comment. Line 40 prints these lines as the help text. |
| 9 | `set -euo pipefail` | Bash "strict mode": `-e` stops on the first failing command, `-u` makes using an unset variable an error, and `pipefail` makes a pipe fail if *any* part fails (not just the last one). |
| 11 | `DIR="${HOME}/.devnotes"` | The app's data folder. |
| 12 | `PORT="${DEVNOTES_PORT:-$(cat "$DIR/port" 2>/dev/null \|\| echo 47821)}"` | Port, in order of preference: the `DEVNOTES_PORT` env var, else the `port` file the app writes, else 47821. `${VAR:-default}` = use the default if VAR is unset or empty. `2>/dev/null` hides "file not found". |
| 13 | `TOKEN="$(cat "$DIR/token" 2>/dev/null \|\| true)"` | Read the token. `\|\| true` stops `set -e` from killing the script when the file is missing; line 14 handles that case with a clearer message. |
| 14 | `[ -n "$TOKEN" ] \|\| { echo "…" >&2; exit 1; }` | Empty token → explain on stderr (`>&2`) and exit with an error code. |
| 16 | `json_str() { python3 -c 'import json,sys; print(json.dumps(sys.argv[1]))' "$1"; }` | Turn any text into a valid JSON string, with quotes, backslashes, newlines and emoji escaped properly. Doing that by hand in bash is error-prone; macOS ships `python3`, so it's used for this. |
| 17 | `abspath() { (cd "${1:-.}" && pwd -P); }` | Absolute physical path of a folder (default `.`). The `( … )` runs in a subshell, so the `cd` doesn't affect the script. `-P` resolves symlinks. |
| 19 | `req() { # method route [body]` | One helper for every HTTP call. |
| 20 | `curl -sS --max-time 2 -X "$1" "http://127.0.0.1:${PORT}$2" \` | `-s` silent (no progress bar), `-S` but still show errors, a 2-second timeout, `-X` the method. `\` continues the command on the next line. |
| 21 | `-H "content-type: application/json" -H "x-devnotes-token: ${TOKEN}" \` | Same headers as the VS Code plugin. |
| 22 | `${3:+--data-binary "$3"}` | `${3:+X}` expands to X **only if** argument 3 (the body) exists, so GET requests send no body. `--data-binary` sends it exactly as given. |
| 23 | `}` | |
| 25 | `cmd="${1:-open}"; shift \|\| true` | First argument is the sub-command (default `open`). `shift` drops it so `$1` becomes the next argument. `\|\| true` because `shift` fails with no arguments, which `set -e` would treat as fatal. |
| 26 | `case "$cmd" in` | Dispatch on the sub-command. |
| 27–28 | `open) req POST /open "{\"path\":…,\"editor\":\"cli\"}" >/dev/null ;;` | `devnotes open [path]`: build `{"path":"/abs/path","editor":"cli"}` and send it. The reply is thrown away (`>/dev/null`), because the visible effect is the note popping up. |
| 29–31 | `add) [ $# -gt 0 ] \|\| { …usage…; exit 2; }; req POST /notes "{…\"text\":$(json_str "$*")}"; echo ;;` | `devnotes add "text"`: needs at least one word. `"$*"` joins all remaining arguments with spaces, so `devnotes add fix the build` works without quotes. It prints the server's JSON reply, then a newline. |
| 32–39 | `ls) req GET "/notes?path=…" \| python3 -c '…' ;;` | `devnotes ls [path]`: URL-encode the path (line 33), fetch the notes, and pipe the JSON into a small Python program that prints the project name and each **open** note, with `(file:line)` if it has a source. A server error (`{"error": …}`) is printed and the script exits non-zero. |
| 40 | `*) sed -n '2,8p' "$0"; exit 2 ;;` | Unknown sub-command: print lines 2–8 of this file (the usage comment) and exit with code 2 (the usual "bad usage" code). |
| 41 | `esac` | End of `case`. |

---

## `Cargo.toml` (workspace root)

| Line | Code | What it does |
|---|---|---|
| 1 | `[workspace]` | One Cargo workspace holds both crates: a shared `target/` folder and one `Cargo.lock`, so `cargo test` and `cargo build` work from the root. |
| 2 | `resolver = "2"` | The modern dependency feature resolver (required for edition-2021 crates in a workspace). |
| 3 | `members = ["core", "app/src-tauri"]` | The two crates. |
| 5 | `[profile.release]` | Settings for `--release` / `cargo tauri build` only. |
| 6 | `lto = true` | Link-time optimisation across all crates: a smaller, faster binary at the cost of slower release builds. |
| 7 | `codegen-units = 1` | Compile each crate as one unit, which allows more optimisation (and slower builds again). |
| 8 | `strip = true` | Remove debug symbols from the release binary. That makes a noticeably smaller `.app`. |

## `core/Cargo.toml`

| Line | Code | What it does |
|---|---|---|
| 1–5 | `[package] name, version, edition, description` | `edition = "2021"` selects the Rust language edition. |
| 7 | `[dependencies]` | |
| 8 | `serde = { version = "1", features = ["derive"] }` | Serialisation framework. `derive` enables `#[derive(Serialize, Deserialize)]`. |
| 9 | `serde_json = "1"` | The JSON format for serde. |
| 10 | `axum = "0.8"` | HTTP server framework. |
| 11 | `tokio = { version = "1", features = ["rt-multi-thread", "net", "macros", "sync"] }` | Async runtime, with only the parts needed: the multi-threaded scheduler, TCP sockets, `#[tokio::main]`/`#[tokio::test]`, and sync primitives. Fewer features means faster builds. |
| 12 | `dirs = "6"` | Finds the home folder portably. |
| 13 | `getrandom = "0.3"` | Secure random bytes from the OS, for the token. |
| 15 | `[dev-dependencies]` | Only for tests and examples, never in the app. |
| 16 | `tempfile = "3"` | Throwaway folders that are deleted automatically. |
| 17 | `tokio = { … features = ["full"] }` | Tests also need tokio's I/O traits (`AsyncReadExt`) for the raw-socket HTTP tests. |

## `app/src-tauri/Cargo.toml`

| Line | Code | What it does |
|---|---|---|
| 1–5 | `[package] name = "devnotes-app" …` | The binary's name. The bundle is renamed to "DevNotes" by `productName` in `tauri.conf.json`. |
| 7–8 | `[build-dependencies] tauri-build = { version = "2" … }` | Used by `build.rs` at compile time. |
| 10 | `[dependencies]` | |
| 11 | `devnotes-core = { path = "../../core" }` | The core crate, used straight from the folder (no publishing needed). |
| 12 | `tauri = { version = "2", features = ["tray-icon", "image-png"] }` | Tauri 2. `tray-icon` enables the menu-bar icon API, and `image-png` lets `Image::from_bytes` decode our PNG. |
| 13 | `tauri-plugin-global-shortcut = "2"` | ⌘⌥N. |
| 14 | `tauri-plugin-window-state = "2"` | Remembers the window position and size. |
| 15–16 | `serde …, serde_json …` | For `View` and the commands. |

## `app/src-tauri/build.rs`

| Line | Code | What it does |
|---|---|---|
| 1–3 | `fn main() { tauri_build::build() }` | Cargo runs `build.rs` **before** compiling the app. Tauri's build step validates `tauri.conf.json`, processes `capabilities/`, generates permission schemas into `gen/` (gitignored), and on Windows embeds the icon. |

## `app/src-tauri/tauri.conf.json`

| Line | Key | What it does |
|---|---|---|
| 2 | `"$schema"` | Lets VS Code autocomplete and validate this file. |
| 3 | `"productName": "DevNotes"` | Name of the `.app`, the `.dmg`, and in menus. |
| 4 | `"version": "0.1.0"` | Shown in Finder's Get Info. |
| 5 | `"identifier": "dev.frankchinedu.devnotes"` | The macOS bundle id (reverse-DNS style). It must be unique; macOS uses it for settings, permissions and the window-state file. |
| 6–8 | `"build": { "frontendDist": "../ui" }` | The folder of web files to embed. It's already plain HTML, so there's no `npm run build` step. |
| 10 | `"withGlobalTauri": true` | Exposes `window.__TAURI__`, so `app.js` can call `invoke` without a bundler. |
| 13 | `"label": "main"` | The id Rust uses in `get_webview_window("main")`. |
| 14 | `"title": "DevNotes"` | |
| 15–18 | `"width": 340, "height": 460, "minWidth": 260, "minHeight": 180` | Sticky-note sized by default. You can resize it but not shrink it until it's unusable. |
| 19 | `"decorations": false` | No native title bar or traffic lights, so it looks like a sticky note. Dragging is handled by `data-tauri-drag-region` in the HTML. |
| 20 | `"alwaysOnTop": true` | Floats above your editor. |
| 21 | `"visible": false` | Starts hidden; it only appears when a project has open notes or you press ⌘⌥N. |
| 22 | `"focus": false` | Doesn't grab focus on creation. |
| 23 | `"resizable": true` | |
| 24 | `"skipTaskbar": true` | No taskbar entry (relevant on Windows and Linux; on macOS the "Accessory" policy hides it from the Dock). |
| 25 | `"visibleOnAllWorkspaces": true` | On macOS, the note follows you across Spaces and desktops, so it's there wherever your editor is. |
| 28–30 | `"security": { "csp": "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'" }` | **Content Security Policy**: the page may only load files bundled with the app. No remote scripts and no inline `<script>`. Inline *styles* are allowed because the browser engine sets some itself. Even if a note's text somehow contained HTML (it can't: we use `textContent`), it couldn't run code or reach the internet. |
| 32–33 | `"bundle": { "active": true` | `cargo tauri build` produces installable bundles. |
| 34 | `"targets": ["app", "dmg"]` | Make `DevNotes.app` and a `.dmg` installer. |
| 35 | `"category": "DeveloperTool"` | The macOS app category (shown in Finder and the App Store). |
| 36–42 | `"icon": [ … ]` | App icons in every format the platforms need: PNGs, `.icns` (macOS), `.ico` (Windows). |
| 43–45 | `"macOS": { "minimumSystemVersion": "11.0" }` | Runs on macOS Big Sur and later. |

## `app/src-tauri/capabilities/default.json`

Tauri 2 is **deny-by-default**: the page can't call any built-in window API
unless it's listed here. (The app's own `#[tauri::command]`s are allowed
automatically.)

| Line | Code | What it does |
|---|---|---|
| 2 | `"$schema": "../gen/schemas/desktop-schema.json"` | Autocomplete for permission names (the schema is generated by `build.rs`). |
| 3 | `"identifier": "default"` | Name of this capability set. |
| 4 | `"description"` | |
| 5 | `"windows": ["main"]` | Applies only to the note window. |
| 7 | `"core:default"` | Basic permissions: the event system (`listen`), app info and so on. |
| 8 | `"core:window:allow-start-dragging"` | Needed for `data-tauri-drag-region`, which calls `startDragging` behind the scenes. |
| 9 | `"core:window:allow-hide"` | Lets the page hide its own window. |

## `app/src-tauri/icons/`

Generated images, not code: `32x32.png`, `128x128.png`, `128x128@2x.png`,
`icon.png`, `icon.icns`, `icon.ico` (the app icon in each size or format), and
`tray.png` (a 44×44 black-on-transparent menu-bar template, embedded with
`include_bytes!` in `main.rs`). To redesign the icon, make one 1024×1024
PNG and run `cargo tauri icon your-icon.png` to regenerate them all.

## `.gitignore`

| Line | Pattern | Why |
|---|---|---|
| 1 | `target/` | Rust build output (gigabytes). |
| 2 | `node_modules/` | npm packages for the extension, restored with `npm install`. |
| 3 | `vscode-extension/out/` | Compiled JS, rebuilt with `npm run compile`. |
| 4 | `app/src-tauri/gen/` | Generated by `build.rs` on every build. |
| 5 | `.DS_Store` | macOS Finder metadata. |

`Cargo.lock` is deliberately **not** ignored: for an application, committing
it means every build uses exactly the same dependency versions.
