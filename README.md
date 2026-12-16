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

## Install (macOS)

Grab the latest build from [Releases](https://github.com/FrankChinedu/devnotes/releases):
`DevNotes_<version>_universal.dmg` (the app, Intel and Apple Silicon) and
`devnotes-<version>.vsix` (the editor extension).

1. Open the `.dmg` and drag **DevNotes** into **Applications**.
2. Open it. The app isn't notarized yet, so macOS blocks it the first time:
   go to **System Settings → Privacy & Security** and click **Open Anyway**.
   If macOS says the app is "damaged", run
   `xattr -dr com.apple.quarantine /Applications/DevNotes.app` and open it again.
3. Install the extension: `code --install-extension devnotes-<version>.vsix`
   (Cursor / Windsurf: drag the `.vsix` into the Extensions view), then reload
   the editor window (⌘⇧P → *Developer: Reload Window*).

A note icon appears in the menu bar. To start DevNotes at login, add it under
System Settings → General → Login Items.

## Build and run from source

### Prerequisites

- macOS 11+ with the Xcode Command Line Tools: `xcode-select --install`
- Rust (stable) via [rustup](https://rustup.rs)
- The Tauri CLI: `cargo install tauri-cli --version "^2" --locked`
- Node.js 18+ and npm (only for the editor extension)

The app is built and tested on macOS. Tauri also targets Windows and Linux, but
those builds haven't been tried yet.

### 1. Run the app in development

```bash
git clone https://github.com/FrankChinedu/devnotes.git
cd devnotes/app
cargo tauri dev
```

The first build takes a few minutes. The app lives in the menu bar (no Dock
icon) and listens on `127.0.0.1:47821`. Until an editor tells it which project
you're in, the note shows "No project". That's what step 2 is for.

### 2. Build and install the editor extension

```bash
cd vscode-extension
npm install
npm run compile
npm run package                                  # → devnotes-<version>.vsix
code --install-extension devnotes-*.vsix --force
```

Reload the editor window, open a folder, and the note follows you. For
Cursor / Windsurf, install the `.vsix` from their Extensions view instead.

To work on the extension itself, open `vscode-extension/` in VS Code, run
`npm run watch`, and press F5 to start an Extension Development Host.

### 3. Build the release app

```bash
cd app
cargo tauri build
# → target/release/bundle/macos/DevNotes.app and bundle/dmg/DevNotes_<version>_aarch64.dmg
```

For a single build that runs on both Apple Silicon and Intel Macs:

```bash
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo tauri build --target universal-apple-darwin
# → target/universal-apple-darwin/release/bundle/dmg/DevNotes_<version>_universal.dmg
```

Bundles are ad-hoc signed (`signingIdentity: "-"` in `tauri.conf.json`), so
they open on other Macs after the **Open Anyway** step above. Signing and
notarizing with an Apple Developer ID would remove that step.

### 4. Optional: the CLI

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
| POST | `/blur` | none (an editor window lost focus) | `204 No Content` |
| GET | `/notes` | `?path=…` | full project notes |
| POST | `/notes` | `{ path?, text, source? }` | `{ name, root, open, total }` |

Debug a plugin without the GUI: `cargo run -p devnotes-core --example headless`.

## Development

```bash
cargo test -p devnotes-core          # storage, notebook and API tests
cargo run -p devnotes-core --example headless   # the API without the GUI
cd app && cargo tauri dev            # the app, with the UI in app/ui
```

Settings live in `~/.devnotes/settings.json`; private notes in
`~/.devnotes/projects/`. Delete `~/.devnotes` to start fresh.

Feedback and bug reports: [open an issue](https://github.com/FrankChinedu/devnotes/issues/new/choose).

## Ideas for later

- Reminders tied to triggers ("show when I'm on `main`", "before `git push`")
- Remote workspaces (SSH / WSL / dev containers)
- Zed and JetBrains plugins
- Start at login from a setting in the app
