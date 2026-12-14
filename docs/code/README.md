# DevNotes: code walkthrough

A guided tour of every file in the project. Each page goes **line by line**
(or a few closely related lines at a time), with line numbers matching the
source, explaining *what* the code does and *why* it's written that way.

## Read in this order

| # | Page | Files covered |
|---|---|---|
| 01 | [Core: lib & store](01-core-lib-and-store.md) | `core/src/lib.rs`, `core/src/store.rs` |
| 02 | [Core: notebook](02-core-notebook.md) | `core/src/notebook.rs` |
| 03 | [Core: server](03-core-server.md) | `core/src/server.rs`, `core/examples/headless.rs` |
| 04 | [App: Rust](04-app-main-rs.md) | `app/src-tauri/src/main.rs` |
| 05 | [App: UI](05-app-ui.md) | `app/ui/index.html`, `app.js`, `style.css` |
| 06 | [VS Code extension](06-vscode-extension.md) | `vscode-extension/src/extension.ts`, `package.json`, `tsconfig.json`, `.vscodeignore` |
| 07 | [CLI & config](07-cli-and-config.md) | `scripts/devnotes`, every `Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `.gitignore` |

## The big picture

```
 VS Code (extension.ts)                 DevNotes.app
 ──────────────────────                 ─────────────────────────────────────────────
 window focused / folder opened         server.rs     (axum on 127.0.0.1:47821)
   └─ POST /open {path} ───────────────▶  auth: x-devnotes-token == ~/.devnotes/token
                                          └─ Notebook::open(path)          notebook.rs
                                               └─ Store::load(path)         store.rs
                                                    project_root() → git root
                                                    read .devnotes.json  or
                                                         ~/.devnotes/projects/<name>-<hash>.json
                                          └─ Hooks::project_opened()        main.rs
                                               emit("devnotes://project") ──▶ app.js render()
                                               show() / hide() the window
   ◀──────────── { name, open: 3 } ───┘
 status bar "📝 3"

 you tick a box in the note
   app.js invoke("toggle_note", {id}) ──▶ #[tauri::command] toggle_note  main.rs
                                          └─ Notebook::toggle → save (atomic rename)
   app.js render(newState)  ◀──────────── returns View
```

## Key design decisions, in one place

- **Core has no GUI code**, so it's fully testable (`cargo test -p devnotes-core`) and reusable (`examples/headless.rs`).
- **One `Notebook`, one `Mutex`**: the window and the HTTP API can't both write at once and clobber each other.
- **Change a copy, save it, then replace** (`mutate_current`): memory never shows something that isn't on disk.
- **Atomic saves** (write `.tmp`, then rename): a crash can't corrupt a notes file.
- **Git root = project**: subfolders share a note; `canonicalize` makes symlinked paths match.
- **Stable FNV-1a hash** in central file names, so notes don't "disappear" after a Rust upgrade.
- **In-repo file wins and holds no local paths**, so it's safe to commit and share.
- **Token + custom header + loopback only**: other users, other machines and websites can't use the API.
- **Pop-up rules**: show if there are open notes, hide if empty, and remember ✕ until you switch projects or add a note.
- **Never steal focus** on automatic pop-ups (macOS "Accessory" activation policy), but **do** focus when you press ⌘⌥N.
- **Editors only send a path.** All behaviour lives in the app, so each new editor needs only a few lines of glue.
