// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use devnotes_core::{server, Notebook, ProjectNotes, Settings, StorageMode, Store, DEFAULT_PORT};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Toggle the note from anywhere. (Cmd+Shift+N is VS Code's "new window",
/// so we stay off it.)
const TOGGLE_SHORTCUT: &str = "CommandOrControl+Alt+N";

/// How long to wait after the editor (or the note) loses focus before hiding.
/// Long enough for the next editor window to announce itself (the plugin
/// debounces focus by 250 ms), so switching editor windows doesn't flicker.
const BLUR_GRACE: Duration = Duration::from_millis(600);

/// What the UI renders.
#[derive(Serialize, Clone)]
struct View {
    #[serde(flatten)]
    notes: ProjectNotes,
    mode: StorageMode,
    open: usize,
}

impl From<ProjectNotes> for View {
    fn from(p: ProjectNotes) -> Self {
        View { mode: p.mode, open: p.open_count(), notes: p }
    }
}

/// Decides when the note should pop up.
#[derive(Default)]
struct Popup {
    /// Root the user dismissed; don't re-pop for it on every editor focus.
    dismissed: Option<String>,
    /// Is an editor window in front? Set by `/open`, cleared by `/blur`.
    editor_focused: bool,
    /// Bumped on every focus change, so a pending hide can tell it's stale.
    focus_gen: u64,
}

struct Ctx {
    app: AppHandle,
    nb: Arc<Notebook>,
    popup: Mutex<Popup>,
    settings: Mutex<Settings>,
}

impl Ctx {
    fn window(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window("main")
    }

    fn push(&self, pn: &ProjectNotes) {
        let _ = self.app.emit("devnotes://project", View::from(pn.clone()));
    }

    fn show(&self) {
        if let Some(w) = self.window() {
            // Show without stealing keyboard focus from the editor.
            let _ = w.show();
        }
    }

    fn hide(&self) {
        if let Some(w) = self.window() {
            let _ = w.hide();
        }
    }

    /// Focus left the editor or the note. Unless it comes back to one of
    /// them within [`BLUR_GRACE`], hide the note.
    fn focus_lost(self: &Arc<Self>) {
        let gen = self.popup.lock().unwrap().focus_gen;
        if !self.settings.lock().unwrap().hide_when_unfocused {
            return;
        }
        let ctx = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(BLUR_GRACE);
            let p = ctx.popup.lock().unwrap();
            if p.focus_gen != gen || p.editor_focused || !ctx.settings.lock().unwrap().hide_when_unfocused {
                return;
            }
            // The user clicked into the note itself: keep it.
            if ctx.window().is_some_and(|w| w.is_focused().unwrap_or(false)) {
                return;
            }
            ctx.hide();
        });
    }
}

/// The API server needs `Hooks` on an owned value; `focus_lost` needs the Arc.
struct ApiHooks(Arc<Ctx>);

impl server::Hooks for ApiHooks {
    fn project_opened(&self, pn: &ProjectNotes, editor: Option<&str>) {
        self.0.project_opened(pn, editor)
    }
    fn notes_changed(&self, pn: &ProjectNotes) {
        self.0.notes_changed(pn)
    }
    fn editor_blurred(&self) {
        {
            let mut p = self.0.popup.lock().unwrap();
            p.editor_focused = false;
            p.focus_gen += 1;
        }
        self.0.focus_lost();
    }
}

impl Ctx {
    fn project_opened(&self, pn: &ProjectNotes, _editor: Option<&str>) {
        self.push(pn);
        let mut popup = self.popup.lock().unwrap();
        popup.editor_focused = true;
        popup.focus_gen += 1;
        if popup.dismissed.as_deref() == Some(pn.root.as_str()) {
            return;
        }
        popup.dismissed = None;
        if pn.open_count() > 0 {
            self.show();
        } else {
            // Nothing to remember here: get out of the way.
            self.hide();
        }
    }

    fn notes_changed(&self, pn: &ProjectNotes) {
        // Only the current project is on screen.
        if self.nb.current().is_some_and(|c| c.root == pn.root) {
            self.push(pn);
            self.popup.lock().unwrap().dismissed = None;
            self.show();
        }
    }
}

type Res = Result<Option<View>, String>;

fn view(r: std::io::Result<ProjectNotes>) -> Res {
    r.map(|p| Some(View::from(p))).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_state(ctx: State<'_, Arc<Ctx>>) -> Res {
    Ok(ctx.nb.current().map(View::from))
}

#[tauri::command]
fn add_note(ctx: State<'_, Arc<Ctx>>, text: String) -> Res {
    view(ctx.nb.add(None, &text, None))
}

#[tauri::command]
fn toggle_note(ctx: State<'_, Arc<Ctx>>, id: u64) -> Res {
    view(ctx.nb.toggle(id))
}

#[tauri::command]
fn edit_note(ctx: State<'_, Arc<Ctx>>, id: u64, text: String) -> Res {
    view(ctx.nb.edit(id, &text))
}

#[tauri::command]
fn delete_note(ctx: State<'_, Arc<Ctx>>, id: u64) -> Res {
    view(ctx.nb.delete(id))
}

#[tauri::command]
fn clear_done(ctx: State<'_, Arc<Ctx>>) -> Res {
    view(ctx.nb.clear_done())
}

#[tauri::command]
fn set_mode(ctx: State<'_, Arc<Ctx>>, mode: StorageMode) -> Res {
    view(ctx.nb.set_mode(mode))
}

/// The × button: hide and remember that this project was dismissed.
#[tauri::command]
fn dismiss(ctx: State<'_, Arc<Ctx>>) {
    ctx.popup.lock().unwrap().dismissed = ctx.nb.current().map(|c| c.root);
    ctx.hide();
}

fn toggle_window(ctx: &Ctx) {
    let Some(w) = ctx.window() else { return };
    if w.is_visible().unwrap_or(false) {
        ctx.popup.lock().unwrap().dismissed = ctx.nb.current().map(|c| c.root);
        let _ = w.hide();
    } else {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = ctx.app.emit("devnotes://focus-input", ());
    }
}

fn build_tray(app: &AppHandle, ctx: Arc<Ctx>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "toggle", "Show / hide note", true, Some(TOGGLE_SHORTCUT))?;
    let auto_hide = CheckMenuItem::with_id(
        app,
        "auto_hide",
        "Hide when editor isn't focused",
        true,
        ctx.settings.lock().unwrap().hide_when_unfocused,
        None::<&str>,
    )?;
    let folder = MenuItem::with_id(app, "folder", "Reveal notes folder", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DevNotes", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &sep, &auto_hide, &folder, &sep2, &quit])?;

    let menu_ctx = ctx.clone();
    let click_ctx = ctx;
    TrayIconBuilder::with_id("devnotes")
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("DevNotes")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, ev| match ev.id().as_ref() {
            "toggle" => toggle_window(&menu_ctx),
            "auto_hide" => {
                // The menu flips the check itself; mirror it into settings.
                let on = auto_hide.is_checked().unwrap_or(true);
                let mut s = menu_ctx.settings.lock().unwrap();
                s.hide_when_unfocused = on;
                if let Err(e) = menu_ctx.nb.store().save_settings(&s) {
                    eprintln!("devnotes: could not save settings: {e}");
                }
            }
            "folder" => reveal(menu_ctx.nb.store().base()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(move |_tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                toggle_window(&click_ctx);
            }
        })
        .build(app)?;
    Ok(())
}

fn reveal(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(target_os = "windows")]
    let cmd = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(path).spawn();
}

fn main() {
    let store = Store::default_location().expect("cannot create ~/.devnotes");
    let token = store.token().expect("cannot create ~/.devnotes/token");
    let settings = store.settings();
    let nb = Arc::new(Notebook::new(store));

    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let ctx = app.state::<Arc<Ctx>>();
                        toggle_window(&ctx);
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            // Clicked away from the note: hide it too, unless the click
            // went back to the editor (which then re-announces itself).
            if let WindowEvent::Focused(false) = event {
                let ctx = window.state::<Arc<Ctx>>();
                ctx.popup.lock().unwrap().focus_gen += 1;
                ctx.focus_lost();
            }
        })
        .setup(move |app| {
            // Menu-bar app: no Dock icon, no Cmd+Tab entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let ctx = Arc::new(Ctx {
                app: app.handle().clone(),
                nb: nb.clone(),
                popup: Mutex::new(Popup::default()),
                settings: Mutex::new(settings),
            });
            app.manage(ctx.clone());
            build_tray(app.handle(), ctx.clone())?;

            if let Ok(sc) = TOGGLE_SHORTCUT.parse::<Shortcut>() {
                if let Err(e) = app.global_shortcut().register(sc) {
                    eprintln!("devnotes: could not register {TOGGLE_SHORTCUT}: {e}");
                }
            }

            // Editor plugins talk to us here.
            let port = std::env::var("DEVNOTES_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
            tauri::async_runtime::spawn(async move {
                let listener = match server::bind(port).await {
                    Ok(l) => l,
                    Err(e) => {
                        eprintln!("devnotes: port {port} unavailable ({e}); is DevNotes already running?");
                        return;
                    }
                };
                let _ = nb.store().write_port(port);
                if let Err(e) = server::serve(listener, nb, Arc::new(ApiHooks(ctx)), token).await {
                    eprintln!("devnotes: server stopped: {e}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            add_note,
            toggle_note,
            edit_note,
            delete_note,
            clear_done,
            set_mode,
            dismiss
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevNotes");
}
