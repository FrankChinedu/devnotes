# 05 · `app/ui/`: the note window (HTML, JavaScript, CSS)

[← Back to index](README.md)

Plain HTML, CSS and JS: no framework and no build step. Tauri loads these
files into the window as they are. That keeps the UI tiny and means there's
no `npm install` for the app.

The JS never touches the disk. It **asks Rust** to do things with
`invoke(...)`, and Rust answers with the full new state, which the JS simply
re-renders. Rust is the source of truth; the page is a view of it.

---

## `app/ui/index.html`

| Line | Code | What it does |
|---|---|---|
| 1 | `<!doctype html>` | Standard HTML5 mode. |
| 2 | `<html lang="en">` | Language, for spellcheck and accessibility. |
| 3 | `<head>` | |
| 4 | `<meta charset="utf-8" />` | So emoji like 🗂 📌 ✕ render correctly. |
| 5 | `<meta name="viewport" …>` | Use the window's real width. Habit more than need on desktop. |
| 6 | `<title>DevNotes</title>` | The window title. Not visible (there's no title bar), but it's how macOS, and our tests, identify the window. |
| 7 | `<link rel="stylesheet" href="style.css" />` | Styles in a separate file because the Content Security Policy in `tauri.conf.json` blocks inline `<script>` and only allows files from the app itself. |
| 8–9 | `</head> <body>` | |
| 10 | `<div class="note">` | The whole sticky note, laid out as a vertical stack: header, input, list, footer. |
| 11 | `<header data-tauri-drag-region>` | The window has no native title bar (`"decorations": false`). `data-tauri-drag-region` tells Tauri that **dragging this element moves the window**. |
| 12 | `<div class="title" data-tauri-drag-region>` | Repeated on the child elements because the drag only starts on the element actually under the mouse. |
| 13 | `<span id="project" …>No project</span>` | The project name, filled in by JS. |
| 14 | `<span id="count" class="count" …></span>` | "3 open". |
| 15 | `</div>` | |
| 16 | `<button id="mode" class="icon" title="">🗂</button>` | Storage toggle. JS sets the icon and the hover text. **Not** a drag region, so clicks work. |
| 17 | `<button id="close" class="icon" title="…">✕</button>` | Dismiss for this project. |
| 18 | `</header>` | |
| 20 | `<form id="add">` | A `<form>`, so pressing **Enter** in the input fires a `submit` event for free. |
| 21–22 | `<input id="input" autocomplete="off" spellcheck="false" placeholder="…" />` | The "add a note" box. Autocomplete and spellcheck are off because notes are often code-ish (`NODE_ENV`, `cargo build`) and red squiggles would just be noise. |
| 23 | `</form>` | |
| 25 | `<ul id="list"></ul>` | JS fills this with one `<li>` per note. |
| 26 | `<p id="empty" class="empty">Nothing to remember here yet.</p>` | Shown only when there are no notes. |
| 28 | `<footer>` | |
| 29 | `<span id="where" class="where"></span>` | "private · ~/.devnotes" or "in repo · .devnotes.json". |
| 30 | `<button id="clear" class="link" hidden>Clear done</button>` | Starts `hidden`; JS shows it when something is ticked. |
| 31–32 | `</footer> </div>` | |
| 33 | `<script src="app.js"></script>` | Loaded **at the end of `<body>`**, so every element above already exists when the script runs. |
| 34–35 | `</body> </html>` | |

---

## `app/ui/app.js`

### Setup (lines 1–5)

| Line | Code | What it does |
|---|---|---|
| 1 | `const { invoke } = window.__TAURI__.core;` | `window.__TAURI__` exists because `"withGlobalTauri": true` is set in `tauri.conf.json`, which avoids needing a bundler to import `@tauri-apps/api`. `invoke(name, args)` calls a Rust `#[tauri::command]` and returns a Promise. |
| 2 | `const { listen } = window.__TAURI__.event;` | `listen(name, handler)` receives events Rust sends with `emit`. |
| 4 | `const $ = (id) => document.getElementById(id);` | A one-letter helper, so `$("list")` replaces `document.getElementById("list")`. |
| 5 | `let state = null;` | The last state Rust sent. `null` = no project yet. Used to undo an edit with Esc and to know the current mode. |

### `render(s)`: draw everything from state (lines 7–41)

This always rebuilds the whole list. With at most a few dozen notes it's
instant, and it means the screen can never drift out of sync with Rust.

| Line | Code | What it does |
|---|---|---|
| 7 | `function render(s) {` | `s` is a `View` from Rust (file 04): `{ root, name, notes, next_id, mode, open }`, or `null`. |
| 8 | `state = s;` | Remember it. |
| 9–10 | `const list = $("list"); list.replaceChildren();` | Empty the list. `replaceChildren()` with no arguments removes every child. |
| 12 | `if (!s) {` | No project yet (the app just started and no editor has spoken). |
| 13–18 | `$("project").textContent = "No project"; … $("input").disabled = true;` | Placeholder header, a hint in the footer, the empty message shown, "Clear done" hidden, and the input disabled, because there's no project to add a note to. |
| 19–20 | `return; }` | |
| 22 | `$("input").disabled = false;` | |
| 23 | `$("project").textContent = s.name;` | Header shows "waiter". `textContent` (never `innerHTML`) means any text, even `<script>`, is shown as plain text and can't run as code. |
| 24 | `$("project").title = s.root;` | Hover the name to see the full path. |
| 25 | `` $("count").textContent = s.open ? `${s.open} open` : ""; `` | "3 open", or nothing when 0. |
| 26 | `const repo = s.mode === "repo";` | The lowercase `"repo"` comes from serde's `rename_all` (file 01). |
| 27 | `$("mode").textContent = repo ? "📌" : "🗂";` | 📌 pinned to the repo, 🗂 filed privately. |
| 28–30 | `$("mode").title = repo ? "…" : "…";` | The hover text says where the notes are now and what clicking will do. |
| 31 | `$("where").textContent = repo ? "in repo · .devnotes.json" : "private · ~/.devnotes";` | Same info in the footer, always visible. |
| 33 | comment | |
| 34 | `const notes = [...s.notes].sort((a, b) => a.done - b.done \|\| a.id - b.id);` | Copy the array (`[...]`, so Rust's order in `state` isn't changed), then sort. In JS `true - false` is `1`, so undone notes (`false` = 0) come first. When equal, `\|\|` falls through to sorting by id, which is creation order. |
| 35 | `for (const n of notes) list.append(item(n));` | Build and add one row per note. |
| 37 | `$("empty").hidden = s.notes.length > 0;` | Show "Nothing to remember" only when the list is empty. |
| 38 | `const done = s.notes.length - s.open;` | Number of ticked notes. |
| 39 | `$("clear").hidden = done === 0;` | Hide "Clear done" when there's nothing to clear. |
| 40 | `` $("clear").textContent = `Clear done (${done})`; `` | |
| 41 | `}` | |

### `item(n)`: one note row (lines 43–75)

| Line | Code | What it does |
|---|---|---|
| 43 | `function item(n) {` | `n` = one `Note`: `{ id, text, done, created_at, source? }`. |
| 44 | `const li = document.createElement("li");` | The row. |
| 45 | `li.className = n.done ? "done" : "";` | The `done` class gives the strikethrough (CSS line 60). |
| 47–49 | `const cb = …"input"; cb.type = "checkbox"; cb.checked = n.done;` | Checkbox reflecting the state. |
| 50 | `cb.addEventListener("change", () => call("toggle_note", { id: n.id }));` | Tick → ask Rust to toggle. Rust replies with the new state and `call` re-renders, which also moves the note to the bottom. |
| 52–53 | `const body = …"div"; body.className = "body";` | Container for the text and the source tag. |
| 54–56 | `const text = …; text.className = "text"; text.textContent = n.text;` | The reminder text, safely as text. |
| 57 | `text.title = "Double-click to edit";` | A discoverability hint on hover. |
| 58 | `text.addEventListener("dblclick", () => startEdit(body, text, n));` | Double-click → inline edit. |
| 59 | `body.append(text);` | |
| 60–65 | `if (n.source) { const src = …"span"; src.className = "src"; src.textContent = n.source; body.append(src); }` | If the note came from "Add note for this line", show `src/main.rs:42` underneath in monospace. |
| 67–70 | `const del = …"button"; del.className = "del"; del.textContent = "✕"; del.title = "Delete";` | Delete button. Invisible until you hover the row (CSS lines 63–64). |
| 71 | `del.addEventListener("click", () => call("delete_note", { id: n.id }));` | |
| 73 | `li.append(cb, body, del);` | Assemble the row in display order. |
| 74–75 | `return li; }` | |

### `startEdit`: inline editing (lines 77–97)

| Line | Code | What it does |
|---|---|---|
| 77 | `function startEdit(body, text, n) {` | |
| 78–80 | `const input = …"input"; input.className = "edit"; input.value = n.text;` | A text box pre-filled with the current text. |
| 81 | `text.replaceWith(input);` | Swap the text for the box in the same spot. |
| 82–83 | `input.focus(); input.select();` | Put the cursor there and select everything, so you can retype or adjust. |
| 84 | `let finished = false;` | Guard flag (see next row). |
| 85–87 | `const finish = (save) => { if (finished) return; finished = true;` | Enter, Esc and clicking away can all fire, and pressing Enter *also* causes a blur when the input is removed. The flag makes sure we act **only once**. |
| 88 | `const v = input.value.trim();` | |
| 89 | `if (save && v && v !== n.text) call("edit_note", { id: n.id, text: v });` | Save only if asked to, the text isn't empty, and it actually changed. That avoids a needless disk write. |
| 90 | `else render(state);` | Otherwise just redraw from the last state, which puts the original text back. |
| 91 | `};` | |
| 92–95 | `input.addEventListener("keydown", (e) => { if (e.key === "Enter") finish(true); if (e.key === "Escape") finish(false); });` | Enter saves; Esc cancels. |
| 96 | `input.addEventListener("blur", () => finish(true));` | Clicking elsewhere saves, which is what people expect. |
| 97 | `}` | |

### `call`: talk to Rust (lines 99–105)

| Line | Code | What it does |
|---|---|---|
| 99 | `async function call(cmd, args = {}) {` | One wrapper for every command that returns state. |
| 100–101 | `try { render(await invoke(cmd, args)); }` | Call the Rust command, wait for its reply (the new `View`), and redraw. |
| 102–104 | `catch (e) { console.error(cmd, e); }` | A Rust `Err(String)` arrives here. It's logged and not shown in the UI. Right-click → Inspect in `cargo tauri dev` lets you see it. |
| 105 | `}` | |

### Wiring up buttons and events (lines 107–126)

| Line | Code | What it does |
|---|---|---|
| 107 | `$("add").addEventListener("submit", async (e) => {` | Enter in the input box. |
| 108 | `e.preventDefault();` | Stop the browser's default "submit = reload the page". |
| 109–110 | `const text = $("input").value.trim(); if (!text) return;` | Ignore blank input. |
| 111 | `$("input").value = "";` | Clear the box straight away, so it feels instant. |
| 112 | `await call("add_note", { text });` | `{ text }` is shorthand for `{ text: text }`. |
| 113 | `});` | |
| 115 | `$("clear").addEventListener("click", () => call("clear_done"));` | |
| 116–118 | `$("mode").addEventListener("click", () => call("set_mode", { mode: state?.mode === "repo" ? "central" : "repo" }));` | Flip storage. `state?.mode` is optional chaining: no crash if `state` is `null`. |
| 119 | `$("close").addEventListener("click", () => invoke("dismiss"));` | ✕ → Rust hides the window and remembers the dismissal. `dismiss` returns nothing, so there's nothing to render. |
| 120–122 | `document.addEventListener("keydown", (e) => { if (e.key === "Escape" && document.activeElement === $("input")) invoke("dismiss"); });` | Esc while in the add box also dismisses. The `activeElement` check makes sure Esc while *editing a note* only cancels the edit (handled in `startEdit`). |
| 124 | `listen("devnotes://project", (e) => render(e.payload));` | Rust pushed new state, because an editor switched project or VS Code added a note. Redraw. |
| 125 | `listen("devnotes://focus-input", () => $("input").focus());` | Sent when you open the note with ⌘⌥N: cursor into the input, ready to type. |
| 126 | `invoke("get_state").then(render);` | On page load, ask for the current state, so a reload during development doesn't show "No project". |

---

## `app/ui/style.css`

| Line | Code | What it does |
|---|---|---|
| 1–10 | `:root { --paper: …; … font: 13px/1.4 -apple-system, … }` | **CSS variables** for the palette: paper yellow, a darker header yellow, ink, muted text, faint lines, an amber accent and a red for delete. Changing a colour here changes it everywhere. The font stack uses the Mac system font first (`-apple-system`), so it looks native, then fallbacks for other OSes. `13px/1.4` = size 13px, line height 1.4. |
| 11–21 | `@media (prefers-color-scheme: dark) { :root { … } }` | When macOS is in Dark Mode, swap the same variables for a dark-paper palette. No other rule needs changing. |
| 22 | `* { box-sizing: border-box; }` | Width includes padding and border, which makes `width: 100%` boxes behave. |
| 23 | `html, body { margin: 0; height: 100%; background: var(--paper); color: var(--ink); overflow: hidden; }` | Fill the window, no page scrollbar (the list scrolls on its own). |
| 24 | `.note { display: flex; flex-direction: column; height: 100%; }` | Vertical stack. Combined with `flex: 1` on the list (line 51), the footer stays at the bottom. |
| 26–32 | `header { display: flex; …; background: var(--paper-2); border-bottom: …; cursor: grab; user-select: none; -webkit-user-select: none; }` | Header row: name on the left, buttons on the right. `cursor: grab` hints it's draggable. `user-select: none` stops dragging from highlighting the text; the `-webkit-` version is for Safari/WebKit, which is what Tauri uses on Mac. |
| 33 | `.title { flex: 1; min-width: 0; … }` | Takes all spare width. `min-width: 0` is the classic flexbox fix that allows the child text to shrink and get "…" instead of pushing the buttons off-screen. |
| 34 | `#project { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }` | Bold name, one line, cut off with "…" if too long. |
| 35 | `.count { color: var(--muted); font-size: 12px; }` | Quieter "3 open". |
| 37 | `button { font: inherit; color: inherit; background: none; border: 0; cursor: pointer; }` | Remove default button styling so the buttons blend in. |
| 38–39 | `.icon {…} .icon:hover {…}` | The 🗂 and ✕ buttons: 24px squares, slightly faded, full strength with a soft background on hover. |
| 40–41 | `.link {…} .link:hover { color: var(--danger); }` | "Clear done" looks like a quiet link and turns red on hover, because it removes things. |
| 43 | `#add { padding: 10px 12px 6px; }` | Space around the input. |
| 44–48 | `#input { width: 100%; …; background: transparent; …; outline: none; }` | Full-width rounded box that shows the paper colour through it. The default blue focus ring is removed… |
| 49 | `#input:focus { border-color: var(--accent); }` | …and replaced with an amber border, so focus is still visible. |
| 51 | `#list { list-style: none; margin: 0; padding: 2px 6px; overflow-y: auto; flex: 1; }` | No bullets. **Scrolls by itself** when long, and `flex: 1` takes the remaining height. |
| 52–55 | `li { display: flex; align-items: flex-start; gap: 8px; padding: 6px; border-radius: 6px; }` | Row: checkbox, text, delete. `flex-start` keeps the checkbox aligned with the first line when the text wraps. |
| 56 | `li:hover { background: var(--line); }` | Subtle row highlight. |
| 57 | `li input[type=checkbox] { …; accent-color: var(--accent); cursor: pointer; flex: none; }` | `accent-color` colours the native checkbox amber. `flex: none` stops it being squashed. |
| 58 | `.body { flex: 1; min-width: 0; }` | The text column takes the remaining width and is allowed to shrink. |
| 59 | `.text { word-wrap: break-word; white-space: pre-wrap; cursor: text; }` | Wrap long words (like URLs) and keep any line breaks in the note. |
| 60 | `li.done .text { text-decoration: line-through; color: var(--muted); }` | Done = struck through and faded. |
| 61 | `.src { display: inline-block; margin-top: 2px; font: 11px ui-monospace, SFMono-Regular, Menlo, monospace; color: var(--muted); }` | `file:line` in small monospace, using the Mac's code font (SF Mono). |
| 62 | `.edit { width: 100%; …; border: 1px solid var(--accent); … }` | The inline edit box has an amber border so it's obvious you're editing. |
| 63–65 | `.del { opacity: 0; … } li:hover .del { opacity: 1; } .del:hover { color: var(--danger); }` | Delete ✕ is invisible until you hover the row, then turns red on hover. That keeps the note calm. |
| 67 | `.empty { color: var(--muted); text-align: center; margin: 24px 0; }` | The "Nothing to remember" message. |
| 68–71 | `footer { display: flex; justify-content: space-between; …; border-top: …; font-size: 11px; }` | Storage label left, "Clear done" right. |
| 72 | `.where { …; text-overflow: ellipsis; }` | Footer label stays on one line. |
