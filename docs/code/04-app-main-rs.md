# 04 · `app/src-tauri/src/main.rs`: the desktop app

[← Back to index](README.md)

This file turns the core into a Mac menu-bar app. It does five jobs:

1. **Starts the server** from file 03, on Tauri's own tokio runtime.
2. **Implements `Hooks`**, which decides when the note pops up or hides.
3. **Exposes commands** the note's JavaScript calls (add, tick, edit…).
4. **Builds the tray icon** and its menu.
5. **Registers the global hotkey** ⌘⌥N.

A quick Tauri primer: a Tauri app is a Rust program that opens native windows
containing a **webview** (on macOS, the system's WebKit, the same engine as
Safari). The window shows HTML/CSS/JS from `app/ui/`. JS calls Rust through
`invoke("command_name", args)`, and Rust pushes to JS with `emit("event", data)`.

---

### Top of file (lines 1–13)

| Line | Code | What it does |
|---|---|---|
| 1–2 | `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` | Only matters on Windows: in release builds, don't open a black console window next to the app. `cfg_attr(condition, attr)` applies the attribute only when the condition is true. It has no effect on macOS. |
| 4 | `use devnotes_core::{server, Notebook, ProjectNotes, StorageMode, Store, DEFAULT_PORT};` | Everything from the core crate. |
| 5 | `use serde::Serialize;` | To send `View` to JavaScript. |
| 6 | `use std::sync::{Arc, Mutex};` | |
| 7–12 | `use tauri::{ … };` | `Image` (tray icon), `Menu`/`MenuItem`/`PredefinedMenuItem` (the tray menu), tray types, `AppHandle` (a cloneable handle to the running app), `Emitter` (adds `.emit()`), `Manager` (adds `.get_webview_window()`, `.manage()`, `.state()`), `State` (command argument type), `WebviewWindow`. Several of these are *traits*: they must be imported for their methods to exist. |
| 13 | `use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};` | The hotkey plugin. `GlobalShortcutExt` adds `app.global_shortcut()`. |

### Hotkey (lines 15–17)

| Line | Code | What it does |
|---|---|---|
| 15–16 | doc comment | ⌘⇧N would conflict with VS Code's "New Window", and a *global* shortcut wins over every app, so it would break VS Code. |
| 17 | `const TOGGLE_SHORTCUT: &str = "CommandOrControl+Alt+N";` | ⌘⌥N on Mac, Ctrl+Alt+N elsewhere. `CommandOrControl` is Tauri's portable name for that. |

### `View`: what the UI receives (lines 19–32)

| Line | Code | What it does |
|---|---|---|
| 19 | doc comment | |
| 20 | `#[derive(Serialize, Clone)]` | Turned into JSON for JavaScript. |
| 21 | `struct View {` | |
| 22–23 | `#[serde(flatten)] notes: ProjectNotes,` | `flatten` puts `ProjectNotes`' fields (`root`, `name`, `notes`, `next_id`) **directly** into the JSON object rather than under a `"notes": {…}` key. JS then reads `s.name`, `s.notes`… |
| 24 | `mode: StorageMode,` | `ProjectNotes.mode` is `#[serde(skip)]` (file 01), so it would be missing from JSON. Re-adding it here means the UI knows whether to show 🗂 or 📌. |
| 25 | `open: usize,` | Pre-computed open count for the "3 open" label. |
| 26 | `}` | |
| 28–32 | `impl From<ProjectNotes> for View { fn from(p) -> Self { View { mode: p.mode, open: p.open_count(), notes: p } } }` | Read `mode` and the count *first*, then move `p` into the struct. Field order in the literal matters here: after `notes: p`, `p` is gone. |

### `Popup`: the "don't nag me" memory (lines 34–39)

| Line | Code | What it does |
|---|---|---|
| 34 | doc comment | |
| 35 | `#[derive(Default)]` | `Popup::default()` gives `dismissed: None`. |
| 36–39 | `struct Popup { dismissed: Option<String> }` | The root of the project you closed with ✕. VS Code re-announces the project **every time its window gets focus**, so without this the note would pop straight back up each time you Cmd+Tab. |

### `Ctx`: the app's shared context (lines 41–68)

| Line | Code | What it does |
|---|---|---|
| 41–45 | `struct Ctx { app: AppHandle, nb: Arc<Notebook>, popup: Mutex<Popup> }` | Everything the hooks and commands need. `AppHandle` reaches windows and events from any thread. `Arc<Notebook>` is the *same* notebook the server uses. `popup` has its own small lock. |
| 47 | `impl Ctx {` | Small helpers. |
| 48–50 | `fn window(&self) -> Option<WebviewWindow> { self.app.get_webview_window("main") }` | Find the note window by the label set in `tauri.conf.json`. It's an `Option` because the window could in theory be closed. |
| 52–54 | `fn push(&self, pn) { let _ = self.app.emit("devnotes://project", View::from(pn.clone())); }` | Send the notes to JavaScript, which listens for `devnotes://project` and re-renders. `let _ =` deliberately ignores the result: if the window isn't ready, there's nothing useful to do. |
| 56–61 | `fn show(&self) { if let Some(w) = self.window() { let _ = w.show(); } }` | Make the window visible. With the "accessory" app type set on line 215, showing a window **doesn't make DevNotes the active app**, so your typing cursor stays in VS Code. That's the "pops up without stealing focus" behaviour. |
| 63–67 | `fn hide(&self) { … w.hide() … }` | Hide it (the window still exists, so showing it again is instant). |
| 68 | `}` | |

### When to pop up: `impl server::Hooks for Ctx` (lines 70–94)

These two functions are the app's behaviour rules.

| Line | Code | What it does |
|---|---|---|
| 70 | `impl server::Hooks for Ctx {` | Satisfies the trait from file 03, so the server can call into the GUI. |
| 71 | `fn project_opened(&self, pn: &ProjectNotes, _editor: Option<&str>) {` | An editor opened or focused a project. The `_` prefix means "unused, on purpose". |
| 72 | `self.push(pn);` | **Always** update the content, even if we stay hidden, so the window is already right when you press ⌘⌥N. |
| 73 | `let mut popup = self.popup.lock().unwrap();` | |
| 74–76 | `if popup.dismissed.as_deref() == Some(pn.root.as_str()) { return; }` | **Rule 1:** if you dismissed *this* project, stay quiet. `as_deref()` turns `Option<String>` into `Option<&str>` so the two sides can be compared. |
| 77 | `popup.dismissed = None;` | **Rule 2:** you've moved to a *different* project, so forget the old dismissal. Coming back later will pop up again. |
| 78–79 | `if pn.open_count() > 0 { self.show(); }` | **Rule 3:** there's something to remember → show it. |
| 80–83 | `else { self.hide(); }` | **Rule 4:** no open notes → hide, even if the previous project's note was showing. An empty sticky note is just clutter. |
| 84 | `}` | |
| 86 | `fn notes_changed(&self, pn: &ProjectNotes) {` | A note was added from VS Code or the CLI. |
| 88 | `if self.nb.current().is_some_and(\|c\| c.root == pn.root) {` | Only react if it's the project currently on screen. A note added for another project is saved, but the window doesn't jump. |
| 89 | `self.push(pn);` | Show the new note in the list. |
| 90 | `self.popup.lock().unwrap().dismissed = None;` | You just added a note, so you clearly want to see it: undo any dismissal. |
| 91 | `self.show();` | Pop up as confirmation that it was saved. |
| 92–94 | `} } }` | |

### Commands the UI calls (lines 96–142)

| Line | Code | What it does |
|---|---|---|
| 96 | `type Res = Result<Option<View>, String>;` | Shorthand for the shared return type. Tauri sends `Ok(v)` to JS as the resolved value of `invoke`, and `Err(s)` as a rejected promise. The error has to be serializable, so it's a `String` rather than `io::Error`. `Option` because there may be no project. |
| 98–100 | `fn view(r: io::Result<ProjectNotes>) -> Res { r.map(\|p\| Some(View::from(p))).map_err(\|e\| e.to_string()) }` | Converts a notebook result into a command result, written once for all commands. |
| 102 | `#[tauri::command]` | Macro that generates the glue to call this function from JS. Argument names become JS keys: `invoke("toggle_note", { id: 3 })`. |
| 103–105 | `fn get_state(ctx: State<'_, Arc<Ctx>>) -> Res { Ok(ctx.nb.current().map(View::from)) }` | Called once when the page loads, so a reload doesn't show an empty note. `State<'_, Arc<Ctx>>` asks Tauri for the value registered with `app.manage()` (line 218). `.map(View::from)` converts the `Option` contents. |
| 107–110 | `fn add_note(ctx, text: String) -> Res { view(ctx.nb.add(None, &text, None)) }` | Typed in the note's input box. `None` path = the current project; no source line. |
| 112–115 | `fn toggle_note(ctx, id: u64)` | Checkbox. |
| 117–120 | `fn edit_note(ctx, id: u64, text: String)` | Double-click edit. |
| 122–125 | `fn delete_note(ctx, id: u64)` | ✕ on a row. |
| 127–130 | `fn clear_done(ctx)` | "Clear done". |
| 132–135 | `fn set_mode(ctx, mode: StorageMode)` | 🗂/📌. JS sends `"repo"` or `"central"`, and serde turns that into the enum thanks to `rename_all = "lowercase"` (file 01). |
| 137 | doc comment | |
| 138–142 | `fn dismiss(ctx) { ctx.popup.lock().unwrap().dismissed = ctx.nb.current().map(\|c\| c.root); ctx.hide(); }` | The ✕ in the header (or Esc): remember which project was dismissed, then hide. Returns nothing. |

Every command is a plain (non-async) function. Tauri runs those on a
separate thread pool, so a slow disk never freezes the window.

### `toggle_window`: hotkey and tray click (lines 144–154)

| Line | Code | What it does |
|---|---|---|
| 144 | `fn toggle_window(ctx: &Ctx) {` | Shared by ⌘⌥N, the tray menu and a left-click on the tray icon. |
| 145 | `let Some(w) = ctx.window() else { return };` | `let … else`: unwrap the window or leave early. |
| 146 | `if w.is_visible().unwrap_or(false) {` | Is it showing? If the call fails, assume not. |
| 147 | `ctx.popup.lock().unwrap().dismissed = ctx.nb.current().map(\|c\| c.root);` | Hiding by hotkey counts as a dismissal, the same as ✕. |
| 148 | `let _ = w.hide();` | |
| 149 | `} else {` | |
| 150 | `let _ = w.show();` | |
| 151 | `let _ = w.set_focus();` | **Unlike** an automatic pop-up, here you *asked* for the note, so take focus… |
| 152 | `let _ = ctx.app.emit("devnotes://focus-input", ());` | …and tell JS to put the cursor in the input box, so you can press ⌘⌥N and start typing straight away. `()` = no data. |
| 153–154 | `} }` | |

### Tray icon (lines 156–193)

| Line | Code | What it does |
|---|---|---|
| 156 | `fn build_tray(app: &AppHandle, ctx: Arc<Ctx>) -> tauri::Result<()> {` | |
| 157 | `let show = MenuItem::with_id(app, "toggle", "Show / hide note", true, Some(TOGGLE_SHORTCUT))?;` | Arguments: id (used to tell which item was clicked), label, enabled, and the shortcut **shown** next to the label. Displaying it doesn't register it; that happens on line 222. |
| 158 | `let folder = MenuItem::with_id(app, "folder", "Reveal notes folder", true, None::<&str>)?;` | `None::<&str>` tells the compiler the type of the empty option, which it can't infer from `None` alone. |
| 159 | `let quit = MenuItem::with_id(app, "quit", "Quit DevNotes", …)?;` | |
| 160 | `let sep = PredefinedMenuItem::separator(app)?;` | A divider line. |
| 161 | `let menu = Menu::with_items(app, &[&show, &folder, &sep, &quit])?;` | Build the menu in that order. |
| 163–164 | `let menu_ctx = ctx.clone(); let click_ctx = ctx;` | Two closures below each need their own `Arc`. Each `move` closure takes ownership of one. |
| 165 | `TrayIconBuilder::with_id("devnotes")` | |
| 166 | `.icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)` | `include_bytes!` embeds the PNG **in the binary at compile time**, so no file is needed at runtime. "Templated" tells macOS the icon is a black-on-transparent template, so it's recoloured automatically for light and dark menu bars like the system icons. (On Windows and Linux it's shown as-is.) |
| 167 | `.tooltip("DevNotes")` | Hover text. |
| 168 | `.menu(&menu)` | Attach the menu… |
| 169 | `.show_menu_on_left_click(false)` | …but only open it on **right**-click, since left-click toggles the note. |
| 170 | `.on_menu_event(move \|app, ev\| match ev.id().as_ref() {` | When a menu item is clicked, match on its id. |
| 171 | `"toggle" => toggle_window(&menu_ctx),` | |
| 172 | `"folder" => reveal(menu_ctx.nb.store().base()),` | Opens `~/.devnotes` in Finder. |
| 173 | `"quit" => app.exit(0),` | Clean exit. |
| 174–175 | `_ => {} })` | Ignore unknown ids. |
| 176–180 | `.on_tray_icon_event(move \|_tray, ev\| { if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev { toggle_window(&click_ctx); } })` | Pattern-match on the event: a left button, on **release** (`Up`) so it fires once per click, not on both press and release. `..` ignores the other fields (position etc.). |
| 181 | `.build(app)?;` | Create it. |
| 182–183 | `Ok(()) }` | |
| 185 | `fn reveal(path: &std::path::Path) {` | Open a folder in the system file browser. |
| 186–191 | `#[cfg(target_os = "macos")] let cmd = "open"; …` | Exactly one of these three lines is compiled, depending on the OS: macOS `open`, Windows `explorer`, Linux `xdg-open`. |
| 192 | `let _ = std::process::Command::new(cmd).arg(path).spawn();` | Start it and don't wait. |
| 193 | `}` | |

### `main`: start everything (lines 195–256)

| Line | Code | What it does |
|---|---|---|
| 195 | `fn main() {` | |
| 196 | `let store = Store::default_location().expect("cannot create ~/.devnotes");` | Create or open `~/.devnotes`. If that's impossible, the app can't work, so `expect` stops with that message. |
| 197 | `let token = store.token().expect(…);` | Create or read the token **before** anything listens, so plugins can always find it. |
| 198 | `let nb = Arc::new(Notebook::new(store));` | The one notebook, shared by the server and the commands. |
| 200 | `tauri::Builder::default()` | Start configuring the app. |
| 201 | `.plugin(tauri_plugin_window_state::Builder::default().build())` | **Remembers the window's size and position** between launches. Put the note in a corner once and it stays there. |
| 202–211 | `.plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(…).build())` | Registers the hotkey plugin with one handler for all shortcuts. |
| 204 | `.with_handler(\|app, _shortcut, event\| {` | Called on key press and on key release. |
| 205 | `if event.state() == ShortcutState::Pressed {` | Only act on press, otherwise it would toggle twice. |
| 206 | `let ctx = app.state::<Arc<Ctx>>();` | Fetch the shared context registered on line 218. |
| 207 | `toggle_window(&ctx);` | |
| 212 | `.setup(move \|app\| {` | Runs once, after Tauri is initialised and the window exists but before the event loop starts. `move` takes ownership of `nb` and `token`. |
| 213–215 | `#[cfg(target_os = "macos")] app.set_activation_policy(tauri::ActivationPolicy::Accessory);` | Makes DevNotes a menu-bar-only app: **no Dock icon, not in ⌘Tab**. This is also what lets the window appear without becoming the active app. |
| 217 | `let ctx = Arc::new(Ctx { app: app.handle().clone(), nb: nb.clone(), popup: Mutex::new(Popup::default()) });` | Build the shared context. |
| 218 | `app.manage(ctx.clone());` | Register it with Tauri so commands can ask for `State<Arc<Ctx>>`. |
| 219 | `build_tray(app.handle(), ctx.clone())?;` | Create the tray icon. `?` aborts startup if that fails. |
| 221 | `if let Ok(sc) = TOGGLE_SHORTCUT.parse::<Shortcut>() {` | Parse `"CommandOrControl+Alt+N"`. |
| 222–224 | `if let Err(e) = app.global_shortcut().register(sc) { eprintln!(…) }` | Register it system-wide. If another app already owns that combo, log it and carry on: the tray still works. |
| 227 | comment | |
| 228 | `let port = std::env::var("DEVNOTES_PORT")…unwrap_or(DEFAULT_PORT);` | Port override for testing; normally 47821. |
| 229 | `tauri::async_runtime::spawn(async move {` | Run the server as a background task on Tauri's tokio runtime, so it doesn't block the UI. |
| 230–236 | `let listener = match server::bind(port).await { Ok(l) => l, Err(e) => { eprintln!(…); return; } };` | If the port is taken, the most likely reason is that DevNotes is **already running**. Log that and give up on the server, but keep the window working. |
| 237 | `let _ = nb.store().write_port(port);` | Tell the CLI the port. |
| 238–240 | `if let Err(e) = server::serve(listener, nb, ctx, token).await { eprintln!(…) }` | Serve forever. `ctx` is passed as `Arc<dyn Hooks>`: Rust converts `Arc<Ctx>` automatically because `Ctx` implements `Hooks`. |
| 241 | `});` | |
| 242–243 | `Ok(()) })` | Setup succeeded. |
| 244–253 | `.invoke_handler(tauri::generate_handler![get_state, add_note, …, dismiss])` | Lists every command JS may call. A command missing from this list gives "command not found" in JS. |
| 254 | `.run(tauri::generate_context!())` | `generate_context!` reads `tauri.conf.json` **at compile time** and bakes in the config, icons and the `app/ui` files. Then the event loop starts and runs until quit. |
| 255 | `.expect("error while running DevNotes");` | |
| 256 | `}` | |
