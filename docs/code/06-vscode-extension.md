# 06 · `vscode-extension/`: the VS Code plugin

[← Back to index](README.md)

The plugin is the "eyes" of the system: it knows which folder you have open
and tells the app. It is written in TypeScript, compiled to
`out/extension.js`, and packed into `devnotes-0.1.0.vsix`. The same `.vsix`
installs in Cursor, Windsurf and Antigravity, because they're all VS Code
underneath.

---

## `src/extension.ts`

### Imports (lines 1–4)

| Line | Code | Why |
|---|---|---|
| 1 | `import * as vscode from "vscode";` | The VS Code extension API. It isn't a real npm package at runtime; VS Code injects it. `@types/vscode` only provides the types. |
| 2 | `import * as fs from "fs";` | To read the token file. |
| 3 | `import * as os from "os";` | `os.homedir()` → `/Users/frank`. |
| 4 | `import * as path from "path";` | Joining and relativising file paths. |

### Types (lines 6–19)

| Line | Code | What it does |
|---|---|---|
| 6–12 | `interface Summary { name; root; open; total }` | The shape of the server's short reply (file 03, `Summary`). TypeScript interfaces exist only at compile time; they give autocomplete and catch typos. |
| 14–19 | `interface Note { id; text; done; source? }` | One note as returned by `GET /notes`. `source?` = may be missing. `created_at` is left out because the plugin doesn't use it. |

### Module state (lines 21–25)

| Line | Code | What it does |
|---|---|---|
| 21 | `const TOKEN_FILE = path.join(os.homedir(), ".devnotes", "token");` | Where the app keeps the secret. |
| 23 | `let status: vscode.StatusBarItem;` | The `📝 3` item in the status bar. Assigned in `activate`. |
| 24 | `let lastSent: string \| undefined;` | The last folder we told the app about, so we don't re-send on every file switch. |
| 25 | `let focusTimer: NodeJS.Timeout \| undefined;` | Debounce timer for window focus (see line 170). |

### Small helpers (lines 27–37)

| Line | Code | What it does |
|---|---|---|
| 27–29 | `function port(): number { return vscode.workspace.getConfiguration("devnotes").get<number>("port", 47821); }` | Reads the `devnotes.port` setting (declared in `package.json`), defaulting to 47821. Read on every call, so changing the setting needs no reload. |
| 31–37 | `function token(): string \| undefined { try { return fs.readFileSync(TOKEN_FILE, "utf8").trim(); } catch { return undefined; } }` | Read the token **every time** rather than caching it. That's cheap, and if the token file is ever recreated, the plugin picks it up without restarting VS Code. If the file doesn't exist (the app has never run), return `undefined` instead of throwing. |

### `api`: the single HTTP helper (lines 39–51)

| Line | Code | What it does |
|---|---|---|
| 39 | `async function api<T>(method: "GET" \| "POST", route: string, body?: unknown): Promise<T> {` | Generic: the caller states what type comes back, e.g. `api<Summary>(…)`. |
| 40–41 | `const t = token(); if (!t) throw new Error("…");` | No token, no point calling. |
| 42 | `` const res = await fetch(`http://127.0.0.1:${port()}${route}`, { `` | `fetch` is built into Node 18+, which VS Code ships, so no HTTP library is needed. `127.0.0.1` rather than `localhost` avoids an IPv6 `::1` lookup that the server isn't listening on. |
| 43 | `method,` | |
| 44 | `headers: { "content-type": "application/json", "x-devnotes-token": t },` | JSON body plus the secret header the server's `auth` checks. |
| 45 | `body: body === undefined ? undefined : JSON.stringify(body),` | GET requests have no body. |
| 46 | `signal: AbortSignal.timeout(2000),` | Give up after 2 seconds. If the app is hung, VS Code isn't held up. |
| 47 | `});` | |
| 48 | `const data = (await res.json().catch(() => ({}))) as any;` | Parse the reply as JSON. If it isn't JSON, use `{}` rather than crash. |
| 49 | ``if (!res.ok) throw new Error(data?.error ?? `HTTP ${res.status}`);`` | Non-2xx → throw with the server's `{"error": "…"}` message if it sent one, otherwise "HTTP 401" etc. `??` = "use the right side if the left is null or undefined". |
| 50 | `return data as T;` | |
| 51 | `}` | |

### `currentFolder`: which project is in front? (lines 53–61)

| Line | Code | What it does |
|---|---|---|
| 53–54 | doc comment | |
| 55 | `function currentFolder(): string \| undefined {` | |
| 56 | `const active = vscode.window.activeTextEditor?.document.uri;` | The file you're editing, if any. |
| 57 | `const ws = active ? vscode.workspace.getWorkspaceFolder(active) : undefined;` | In a **multi-root workspace** (several folders in one window), find which folder that file belongs to. |
| 58 | `const folder = ws ?? vscode.workspace.workspaceFolders?.[0];` | Otherwise, the first (usually the only) folder. `?.[0]` = no crash if no folder is open. |
| 59 | `if (!folder \|\| folder.uri.scheme !== "file") return undefined;` | Only local folders. Remote ones (SSH, WSL, containers) have schemes like `vscode-remote`, and their paths don't exist on your Mac, so the app couldn't find them. |
| 60 | `return folder.uri.fsPath;` | Plain path like `/Users/frank/frank/work/waiter`. The app turns it into the git root. |
| 61 | `}` | |

### `showSummary`: the status-bar item (lines 63–76)

| Line | Code | What it does |
|---|---|---|
| 63 | `function showSummary(s: Summary \| undefined, offline = false) {` | |
| 64–67 | `if (offline) { status.text = "$(note) off"; status.tooltip = "…"; status.command = "devnotes.reconnect"; }` | App not reachable: show "📝 off". Clicking it retries. `$(note)` is VS Code's syntax for a built-in icon (Codicon). |
| 68 | `} else if (s) {` | |
| 69 | ``status.text = s.open ? `$(note) ${s.open}` : "$(note)";`` | "📝 3", or just "📝" when nothing is open. |
| 70–72 | `status.tooltip = s.open ? "3 open notes for waiter. Click to view." : "No open notes… Click to add one.";` | Correct singular or plural: "1 open note" vs "2 open notes". |
| 73 | `status.command = s.open ? "devnotes.listNotes" : "devnotes.addNote";` | The click does the useful thing: view the notes if there are some, add one if there are none. |
| 74 | `}` | |
| 75 | `status.show();` | |
| 76 | `}` | |

### `announce`: "I'm on this project" (lines 78–94)

| Line | Code | What it does |
|---|---|---|
| 78 | doc comment | |
| 79 | `async function announce(force = false) {` | `force` = send even if it's the same folder as last time. |
| 80 | `const folder = currentFolder();` | |
| 81–84 | `if (!folder) { status.hide(); return; }` | No folder open (an empty window): hide the badge. |
| 85 | `if (!force && folder === lastSent) return;` | Switching files *within* the same project shouldn't hit the app every time. |
| 86–87 | `try { const s = await api<Summary>("POST", "/open", { path: folder, editor: vscode.env.appName });` | Tell the app. `vscode.env.appName` is "Visual Studio Code", "Cursor", etc. |
| 88 | `lastSent = folder;` | Only recorded on success… |
| 89 | `showSummary(s);` | …then update the badge. |
| 90–93 | `} catch { lastSent = undefined; showSummary(undefined, true); }` | On failure, show "off", and forget `lastSent` so the next attempt definitely sends. |
| 94 | `}` | |

### `addNote`: the input box (lines 96–126)

| Line | Code | What it does |
|---|---|---|
| 96 | `async function addNote(withSource: boolean) {` | `true` for "Add note for this line", `false` for plain "Add note". |
| 97–101 | `const folder = currentFolder(); if (!folder) { showWarningMessage(…); return; }` | |
| 102 | `const editor = vscode.window.activeTextEditor;` | |
| 103–104 | `let source: string \| undefined; let prefill = "";` | |
| 105 | `if (editor) {` | |
| 106 | `const sel = editor.document.getText(editor.selection).trim();` | Any highlighted text. |
| 107 | `if (sel && !sel.includes("\n") && sel.length < 120) prefill = sel;` | If you highlighted a short single-line snippet (like `TODO: prod template`), pre-fill the box with it. Multi-line or huge selections are skipped. |
| 108 | `if (withSource && editor.document.uri.scheme === "file") {` | Only record a location for real files, not untitled buffers. |
| 109 | `const rel = path.relative(folder, editor.document.uri.fsPath);` | Make it relative to the project (`src/main.rs`), so it still works if the repo moves and means the same thing to teammates. |
| 110 | `` source = `${rel}:${editor.selection.active.line + 1}`; `` | VS Code lines are 0-based, humans count from 1. |
| 111–112 | `} }` | |
| 113–118 | `const text = await vscode.window.showInputBox({ title, prompt, placeHolder, value: prefill });` | VS Code's built-in input box at the top of the window. The title shows the source line when there is one. |
| 119 | `if (!text?.trim()) return;` | Esc (→ `undefined`) or blank → do nothing. |
| 120–122 | `try { const s = await api<Summary>("POST", "/notes", { path: folder, text, source }); showSummary(s); }` | Send it. The path is sent explicitly, so the note goes to *this* window's project even if another window was focused last. The badge updates to the new count. |
| 123–125 | `catch (e: any) { showErrorMessage(…) }` | Unlike `announce`, a failure here is shown, because you explicitly tried to add something. |
| 126 | `}` | |

### `listNotes`: pick a note, jump to it (lines 128–156)

| Line | Code | What it does |
|---|---|---|
| 128–130 | `async function listNotes() { const folder = currentFolder(); if (!folder) return;` | |
| 131–135 | `` const p = await api<{…}>("GET", `/notes?path=${encodeURIComponent(folder)}`); `` | Fetch the full notes. `encodeURIComponent` escapes spaces, `&` and so on in the path so the query string stays valid. |
| 136 | `const open = p.notes.filter((n) => !n.done);` | Only unfinished ones. |
| 137–141 | `const items: (vscode.QuickPickItem & { note?: Note })[] = open.map((n) => ({ label: n.text, description: n.source, note: n }));` | One Quick Pick row per note: text as the label, `file:line` greyed out beside it. The type `QuickPickItem & { note?: Note }` lets us attach the note itself to each row. |
| 142 | `items.push({ label: "$(add) Add a note…" });` | A last row to add one. It has no `note`, which is how we tell it apart. |
| 143 | ``const pick = await vscode.window.showQuickPick(items, { title: `DevNotes · ${p.name}` });`` | The searchable dropdown (like ⌘P). |
| 144 | `if (!pick) return;` | Esc. |
| 145 | `if (!pick.note) return addNote(false);` | The "Add a note…" row. |
| 146 | comment | |
| 147 | `const src = pick.note.source?.match(/^(.*):(\d+)$/);` | Split `"src/main.rs:42"` into the file and the line. The regex takes everything up to the *last* `:number`, so paths that contain `:` still work. |
| 148 | `if (src) {` | Notes without a source just close the list. |
| 149 | `const doc = await vscode.workspace.openTextDocument(path.join(p.root, src[1]));` | Open the file (relative to the project root the server returned). |
| 150 | `const line = Math.max(0, Number(src[2]) - 1);` | Back to 0-based, never negative. |
| 151 | `await vscode.window.showTextDocument(doc, { selection: new vscode.Range(line, 0, line, 0) });` | Show it with the cursor on that line. |
| 152 | `}` | |
| 153–155 | `} catch (e: any) { showErrorMessage(…) }` | E.g. the file was deleted since the note was taken. |
| 156 | `}` | |

### `activate` / `deactivate`: lifecycle (lines 158–181)

| Line | Code | What it does |
|---|---|---|
| 158 | `export function activate(ctx: vscode.ExtensionContext) {` | VS Code calls this once, when `activationEvents` fires (`onStartupFinished`: shortly after the window loads, so it never slows startup). |
| 159 | `status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);` | Left side of the status bar. `50` is the priority; higher numbers sit further left. |
| 160 | `ctx.subscriptions.push(` | Everything pushed here is **disposed automatically** when the extension unloads. That's how VS Code avoids leaks. |
| 161 | `status,` | |
| 162–165 | `vscode.commands.registerCommand("devnotes.addNote", …), … "devnotes.reconnect" …` | Connect the command ids declared in `package.json` to the functions. |
| 166 | comment | |
| 167 | `vscode.window.onDidChangeWindowState((s) => {` | Fires when this VS Code window gains or loses OS focus. |
| 168 | `if (!s.focused) return;` | Only care about *gaining* focus. |
| 169–170 | `clearTimeout(focusTimer); focusTimer = setTimeout(() => announce(true), 250);` | **Debounce**: Cmd+Tabbing quickly through windows would fire many events. Waiting 250ms after the last one means only the window you settle on announces itself. `force` is `true` because coming *back* to a window should re-show its note even if it's the same project as before. |
| 171 | `}),` | |
| 172 | comment | |
| 173 | `vscode.window.onDidChangeActiveTextEditor(() => announce()),` | Switching to a file in another folder of a multi-root workspace. Not forced, so it's a no-op within the same project (line 85). |
| 174 | `vscode.workspace.onDidChangeWorkspaceFolders(() => announce(true))` | You added or removed folders, or opened a different one. |
| 175 | `);` | |
| 176 | `announce(true);` | Announce once on startup. This is the moment the note pops up when you open a project. |
| 177 | `}` | |
| 179–181 | `export function deactivate() { clearTimeout(focusTimer); }` | Cancel a pending announce on shutdown. Everything else was disposed through `subscriptions`. |

---

## `vscode-extension/package.json`, the extension manifest

| Line | Code | What it does |
|---|---|---|
| 1 | `{` | |
| 2 | `"name": "devnotes",` | Internal id. Together with the publisher, it forms the extension id `frankchinedu.devnotes`. |
| 3 | `"displayName": "DevNotes",` | Name shown in the Extensions view. |
| 4 | `"description": "…",` | |
| 5 | `"version": "0.1.0",` | Bump this to publish an update. |
| 6 | `"publisher": "frankchinedu",` | Required by `vsce`. Must match a Marketplace publisher if you ever publish. |
| 7 | `"license": "MIT",` | |
| 8 | `"engines": { "vscode": "^1.85.0" },` | Minimum VS Code version (late 2023). Covers current Cursor and other forks. |
| 9 | `"categories": ["Other"],` | Marketplace category. |
| 10 | `"extensionKind": ["ui"],` | **Run on your Mac, not on a remote machine.** With SSH or containers, extensions normally run on the remote side, where `127.0.0.1:47821` would be the *server's* localhost, not your Mac's. |
| 11 | `"main": "./out/extension.js",` | The compiled entry point. |
| 12 | `"activationEvents": ["onStartupFinished"],` | When to call `activate`. |
| 13 | `"contributes": {` | Things the extension adds to VS Code's UI. |
| 14–19 | `"commands": [ … ]` | The four commands and their Command Palette titles. |
| 20–22 | `"keybindings": [ { "command": "devnotes.addNote", "key": "ctrl+alt+m", "mac": "cmd+alt+m" } ]` | ⌘⌥M adds a note. Change it in VS Code's Keyboard Shortcuts if it clashes with something you use. |
| 23–27 | `"menus": { "editor/context": [ { "command": "devnotes.addNoteAtLine", "group": "9_devnotes" } ] }` | Adds "Add note for this line" to the editor's right-click menu. The group name controls placement; groups sort by name, so `9_` puts it near the bottom. |
| 28–37 | `"configuration": { … "devnotes.port": { "type": "number", "default": 47821, … } }` | Declares the setting read by `port()`. It appears under Settings → DevNotes. |
| 38 | `},` | |
| 39–43 | `"scripts": { "compile": "tsc -p .", "watch": "tsc -w -p .", "package": "vsce package --no-dependencies" }` | `npm run compile` builds once, `watch` rebuilds on save, and `package` makes the `.vsix`. `--no-dependencies` because the extension has no runtime npm dependencies at all. |
| 44–49 | `"devDependencies": { "@types/node", "@types/vscode", "@vscode/vsce", "typescript" }` | Build-time only: type definitions, the packager, the compiler. None of it ships in the `.vsix`. |
| 50 | `}` | |

## `vscode-extension/tsconfig.json`

| Line | Code | What it does |
|---|---|---|
| 1–2 | `{ "compilerOptions": {` | |
| 3 | `"module": "commonjs",` | Output `require()`-style JS, which is what VS Code's extension host loads. |
| 4 | `"target": "ES2022",` | Modern JS output (async/await, `??`, `?.` kept as-is), which VS Code's Node supports. |
| 5 | `"lib": ["ES2022"],` | Built-in types available. No `"DOM"`, because there's no browser here. `fetch`'s types come from `@types/node`. |
| 6 | `"outDir": "out",` | Compiled JS goes to `out/`. |
| 7 | `"rootDir": "src",` | Sources live in `src/`. |
| 8 | `"strict": true,` | All strict type checks on (null checks etc.). |
| 9 | `"sourceMap": true` | `.map` files so debugger breakpoints line up with the `.ts`. |
| 10–11 | `} }` | |

## `vscode-extension/.vscodeignore`

What **not** to pack into the `.vsix` (like `.gitignore`, but for packaging).

| Line | Pattern | Why |
|---|---|---|
| 1 | `src/**` | TypeScript sources; only the compiled `out/` is needed. |
| 2 | `tsconfig.json` | Build config. |
| 3 | `**/*.map` | Source maps, only useful for debugging. |
| 4 | `node_modules/**` | Dev tools only; nothing is needed at runtime. |

The other two files, `README.md` (shown on the extension's page in VS Code)
and `LICENSE`, are prose rather than code.
