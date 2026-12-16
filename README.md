# DevNotes

Sticky notes that belong to a codebase. Open a project in your editor and its
note pops up with the things you told yourself not to forget ("create a
template for production", "remove the debug flag before merging").

```
┌────────────── your editor ──────────────┐        ┌──── DevNotes (menu bar) ────┐
│ VS Code / Cursor / Zed / JetBrains / …  │  POST  │ Rust core                    │
│   tiny plugin: "project X is in front"  │ ─────▶ │  • localhost API (token)     │
│   add note, status-bar count            │        │  • per-project storage       │
└─────────────────────────────────────────┘        │ Tauri window: floating note  │
                                                   └──────────────────────────────┘
```

![DevNotes](docs/screenshot.png)

## What's here

| Folder | What it is |
|---|---|
| `core/` | `devnotes-core` Rust crate: storage, git-root detection, localhost HTTP API. Fully tested. |
| `app/` | Tauri 2 menu-bar app: floating always-on-top note, tray icon, global hotkey. |
| `vscode-extension/` | VS Code plugin (also works in Cursor, Windsurf, Antigravity). |
| `scripts/devnotes` | CLI for terminals and any editor that can run a command. |

**New to the code?** Start with the line-by-line walkthrough in [`docs/code/`](docs/code/README.md).

## Run it on your Mac

You need Rust (you have it) and the Tauri CLI:

```bash
cargo install tauri-cli --version "^2" --locked
cd app
cargo tauri dev          # run it
cargo tauri build        # → target/release/bundle/macos/DevNotes.app (+ .dmg)
```

Drag `DevNotes.app` into Applications. To start it at login, add it under
System Settings → General → Login Items.

Install the editor plugin:

```bash
code --install-extension vscode-extension/devnotes-0.1.0.vsix
# Cursor: cursor --install-extension …   (or drag the .vsix into the Extensions view)
```

Optional CLI:

```bash
ln -s "$PWD/scripts/devnotes" /usr/local/bin/devnotes
```

## Using it

- Open a project in VS Code. If it has open notes, the note pops up next to
  your editor **without taking focus**. If it doesn't, nothing appears.
- Switch editor windows and the note switches with you.
- Switch to another app (browser, Slack, …) and the note hides; come back to
  your editor and it returns. Turn this off from the menu-bar icon:
  **Hide when editor isn't focused** (saved in `~/.devnotes/settings.json`).
- **Add**: type in the note, or in VS Code run **DevNotes: Add note**
  (`⌘⌥M`), or right-click → **Add note for this line** (saves `file:line`).
- **Show / hide anywhere**: `⌘⌥N`, or click the menu-bar icon.
- **✕** hides the note for that project until you open another one or add a note.
- Double-click a note to edit it. Tick it when done, then **Clear done**.
- Status bar shows `📝 3` (open notes); click to list them and jump to the source line.

### Where notes live

Toggle per project with the 🗂 / 📌 button:

- **🗂 Private** (default): `~/.devnotes/projects/<name>-<hash>.json`. Your repo stays clean.
- **📌 In repo**: `<repo>/.devnotes.json`. Commit it to share with your team,
  or add it to `.gitignore` to keep it local but tied to the code.

Subfolders resolve to their git root, so `repo/src/api` and `repo` share one note.

## Other editors

Anything that can run a command on project open can use the CLI:

```bash
devnotes open [path]      # show this project's note
devnotes add "text"       # add a note
devnotes ls               # list open notes
```

Example: show the note whenever you `cd` into a repo (zsh):

```zsh
autoload -U add-zsh-hook
_devnotes_cd() { git rev-parse --is-inside-work-tree &>/dev/null && devnotes open . 2>/dev/null & ; }
add-zsh-hook chpwd _devnotes_cd
```

Native plugins for Zed / JetBrains / Neovim just need to `POST /open` (see below).

## The API

The app listens on `127.0.0.1:47821`. Every request except `/health` needs the
header `x-devnotes-token: <contents of ~/.devnotes/token>`. The token file is
created on first run with `0600` permissions. Because it's a custom header,
browsers have to send a CORS preflight first, which the app never answers, so
websites you visit can't read or write your notes.

| Method | Route | Body / query | Returns |
|---|---|---|---|
| GET | `/health` | none | `{ ok, app, version }` |
| POST | `/open` | `{ path, editor? }` | `{ name, root, open, total }` |
| GET | `/notes` | `?path=…` | full project notes |
| POST | `/notes` | `{ path?, text, source? }` | `{ name, root, open, total }` |

Debug a plugin without the GUI: `cargo run -p devnotes-core --example headless`.

## Development

```bash
cargo test -p devnotes-core
cd vscode-extension && npm install && npm run compile && npm run package
```

## Ideas for later

- Reminders tied to triggers ("show when I'm on `main`", "before `git push`")
- Remote workspaces (SSH / WSL / dev containers)
- Zed and JetBrains plugins
- Start at login from a setting in the app
