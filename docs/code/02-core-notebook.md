# 02 · `core/src/notebook.rs`

[← Back to index](README.md)

`Store` (file 01) knows how to read and write files but holds no state.
`Notebook` adds **state**: which project is in front of you right now. It is
also the **only** place notes get changed. Two different things change notes:

1. the note window (you tick a box), running on Tauri's command threads, and
2. the HTTP API (VS Code adds a note), running on the async server.

Both go through one `Notebook` shared with `Arc`, and every change happens
while holding one `Mutex`, so two writers can never clobber each other's save.

---

### Imports (lines 1–4)

| Line | Code | Why |
|---|---|---|
| 1 | `use crate::store::{now_secs, Note, ProjectNotes, StorageMode, Store};` | `crate::` means "this crate". These are the storage pieces from file 01. |
| 2 | `use std::io;` | Same error type as the store. |
| 3 | `use std::path::Path;` | |
| 4 | `use std::sync::Mutex;` | A lock that lets only one thread at a time touch the current project. |

### The struct (lines 6–12)

| Line | Code | What it does |
|---|---|---|
| 6–8 | doc comment | States the design rule above. |
| 9 | `pub struct Notebook {` | Note it isn't `Clone`; it gets shared with `Arc<Notebook>` instead, so there's only ever one. |
| 10 | `store: Store,` | Needs no lock: `Store` holds only a path and never changes. |
| 11 | `current: Mutex<Option<ProjectNotes>>,` | The open project's notes, or `None` before any editor has said anything. The `Mutex` makes reads and writes from different threads safe, which is also what makes `Notebook` `Sync` and therefore shareable. |
| 12 | `}` | |

### Error helpers (lines 14–20)

| Line | Code | What it does |
|---|---|---|
| 14–16 | `fn not_found(id: u64) -> io::Error { … }` | Builds "note 7 not found". `ErrorKind::NotFound` matters: the server maps it to HTTP **404** (see file 03). |
| 18–20 | `fn no_project() -> io::Error { … }` | For actions that need an open project when there isn't one. Also `NotFound`. |

### Constructor and accessors (lines 22–33)

| Line | Code | What it does |
|---|---|---|
| 22 | `impl Notebook {` | |
| 23–25 | `pub fn new(store: Store) -> Self { Self { store, current: Mutex::new(None) } }` | Takes ownership of the store and starts with no project. |
| 27–29 | `pub fn store(&self) -> &Store { &self.store }` | Lets the server read notes for *any* project without making it current (`GET /notes`), and lets the app find the base folder. |
| 31 | `pub fn current(&self) -> Option<ProjectNotes> {` | Snapshot of the open project. |
| 32 | `self.current.lock().unwrap().clone()` | `lock()` waits for the mutex and returns a guard. `unwrap()` only fails if another thread panicked while holding the lock ("poisoned"); crashing then is reasonable. `.clone()` copies the data out, so the lock is released at the end of the line and callers never hold it. |
| 33 | `}` | |

### `open`: an editor says "I'm on project X" (lines 35–41)

| Line | Code | What it does |
|---|---|---|
| 35–36 | doc comment | |
| 37 | `pub fn open(&self, path: &Path) -> io::Result<ProjectNotes> {` | Called for every `POST /open`. |
| 38 | `let pn = self.store.load(path)?;` | **Re-read from disk every time**, even for the same project. That way, if `git pull` brought in a teammate's `.devnotes.json`, or you edited the file by hand, the note shows the new content. The read happens *before* taking the lock, so slow disk I/O doesn't block the UI. |
| 39 | `*self.current.lock().unwrap() = Some(pn.clone());` | Lock, replace the current project, unlock (the guard is dropped at the `;`). `*` writes *through* the guard into the `Option` inside. |
| 40 | `Ok(pn)` | Return a copy so the server can build its reply. |
| 41 | `}` | |

### `add`: a new reminder (lines 43–76)

This is the most involved function, because a note can be added to the
current project (typed in the window) **or** to whichever project VS Code
names, which might not be the one on screen. For example, two VS Code
windows are open and you add a note from the one that isn't focused.

| Line | Code | What it does |
|---|---|---|
| 43–44 | doc comment | |
| 45 | `pub fn add(&self, path: Option<&Path>, text: &str, source: Option<String>) …` | `path: None` = "the current project" (the window). `Some(p)` = "the project containing p" (the API). |
| 46 | `let text = text.trim();` | Drop surrounding spaces and newlines. |
| 47–49 | `if text.is_empty() { return Err(… InvalidInput …) }` | Reject blank notes. `InvalidInput` becomes HTTP **400** in the server. |
| 50 | `let mut cur = self.current.lock().unwrap();` | Take the lock **for the whole function**, so nothing else can change notes between our read and our save. `mut` because we may replace what's inside. |
| 51–54 | `let target_root = match path { Some(p) => Some(project_root(p)?…), None => None };` | If a path was given, work out its repo root as a string, so it can be compared with `c.root`. |
| 55–59 | `let is_current = match (&target_root, cur.as_ref()) { … };` | Match on a *pair* to decide whether this note goes to the project on screen. |
| 56 | `(None, Some(_)) => true,` | No path given, and a project is open: yes, add to the current one. |
| 57 | `(Some(r), Some(c)) => *r == c.root,` | A path was given: yes only if it's the same repo as the current one. |
| 58 | `_ => false,` | Anything else (e.g. no project is open yet). |
| 60–61 | `let mut pn = if is_current { cur.clone().unwrap() }` | Work on a copy of the current project. `unwrap` is safe: `is_current` is only true when `cur` is `Some`. |
| 62–66 | `else { match path { Some(p) => self.store.load(p)?, None => return Err(no_project()) } }` | Otherwise load the target project from disk. With no path and no open project, there's nowhere to put the note: error. |
| 68 | `let id = pn.next_id.max(1);` | `max(1)` guards against an old file where `next_id` was 0, so ids always start at 1. |
| 69 | `pn.next_id = id + 1;` | Reserve the next id. |
| 70 | `pn.notes.push(Note { id, text: text.to_string(), done: false, created_at: now_secs(), source });` | Append the note. `text.to_string()` turns the borrowed `&str` into an owned `String`. |
| 71 | `self.store.save(&pn)?;` | Write to disk (atomically, see file 01). If this fails we return early **without** touching `cur`, so memory and disk stay in agreement. |
| 72–74 | `if is_current { *cur = Some(pn.clone()); }` | Only after a successful save, update what's on screen. A note added to another project doesn't switch the window to it. |
| 75 | `Ok(pn)` | The server returns the new counts to VS Code. |
| 76 | `}` | The lock guard `cur` is dropped here, releasing the lock. |

### `mutate_current`: the shared edit pattern (lines 78–86)

Toggle, edit, delete and clear-done all follow the same steps: lock → copy →
change the copy → save → only then replace. Writing that once avoids four
slightly different versions of it.

| Line | Code | What it does |
|---|---|---|
| 78 | `fn mutate_current(&self, f: impl FnOnce(&mut ProjectNotes) -> io::Result<()>) -> io::Result<ProjectNotes> {` | Takes a closure `f` that edits the notes. `FnOnce` = it's called exactly once, the most permissive closure kind. The closure may fail (e.g. "note not found"). Private: not `pub`. |
| 79 | `let mut cur = self.current.lock().unwrap();` | Lock for the whole operation. |
| 80 | `let pn = cur.as_mut().ok_or_else(no_project)?;` | `as_mut` turns `&mut Option<T>` into `Option<&mut T>`. No project open → error. |
| 81 | `let mut next = pn.clone();` | Edit a **copy**… |
| 82 | `f(&mut next)?;` | …run the specific change; if it errors, return, and the real data is untouched… |
| 83 | `self.store.save(&next)?;` | …save the copy; if saving fails, still untouched… |
| 84 | `*pn = next.clone();` | …and only now make it real in memory. The window can never show a state that isn't on disk. |
| 85 | `Ok(next)` | Return the new state; the app sends it straight to the UI to re-render. |
| 86 | `}` | |

### The four edits (lines 88–124)

Each one passes a small closure to `mutate_current`.

| Line | Code | What it does |
|---|---|---|
| 88 | `pub fn toggle(&self, id: u64) …` | Checkbox clicked. |
| 89 | `self.mutate_current(\|pn\| {` | |
| 90 | `let n = pn.notes.iter_mut().find(\|n\| n.id == id).ok_or_else(\|\| not_found(id))?;` | Find the note by id, mutably. `find` returns `Option<&mut Note>`; missing → 404 error. |
| 91 | `n.done = !n.done;` | Flip it. |
| 92–94 | `Ok(()) }) }` | |
| 96 | `pub fn edit(&self, id: u64, text: &str) …` | Double-click edit saved. |
| 97 | `let text = text.trim().to_string();` | Trim and own the string **outside** the closure, so the closure can move it in. |
| 98 | `self.mutate_current(\|pn\| {` | |
| 99–101 | `if text.is_empty() { return Err(…) }` | Editing a note to blank isn't allowed. The UI simply re-renders the old text in that case. |
| 102 | `let n = … find …;` | Same lookup as toggle. |
| 103 | `n.text = text;` | Move the new text in. This is why the closure is `FnOnce`: it gives away `text`, so it can only run once. |
| 104–106 | `Ok(()) }) }` | |
| 108 | `pub fn delete(&self, id: u64) …` | ✕ on a note. |
| 110 | `let before = pn.notes.len();` | Count before. |
| 111 | `pn.notes.retain(\|n\| n.id != id);` | Keep every note except this id. `retain` filters the `Vec` in place. |
| 112–114 | `if pn.notes.len() == before { return Err(not_found(id)); }` | Nothing removed means the id didn't exist. |
| 115–117 | `Ok(()) }) }` | |
| 119 | `pub fn clear_done(&self) …` | "Clear done (n)" link. |
| 121 | `pn.notes.retain(\|n\| !n.done);` | Keep only unfinished notes. |
| 122–124 | `Ok(()) }) }` | |

### `set_mode`: move between private and in-repo (lines 126–131)

| Line | Code | What it does |
|---|---|---|
| 126 | `pub fn set_mode(&self, mode: StorageMode) …` | 🗂/📌 button. |
| 127 | `let mut cur = self.current.lock().unwrap();` | Lock. |
| 128 | `let pn = cur.as_mut().ok_or_else(no_project)?;` | Current project, mutably. |
| 129 | `self.store.set_mode(pn, mode)?;` | `Store::set_mode` writes the new file, then deletes the old one (file 01, lines 193–204). It updates `pn.mode` in place. It doesn't use `mutate_current`, because only the file location changes, not the notes. |
| 130 | `Ok(pn.clone())` | |
| 131–132 | `} }` | End of `impl Notebook`. |

---

## Tests (lines 134–222)

| Line | Code | What it does |
|---|---|---|
| 134 | `#[cfg(test)]` | This module is compiled only for `cargo test`, never into the app. |
| 135 | `mod tests {` | |
| 136 | `use super::*;` | Bring everything from the file above into scope. |
| 137 | `use std::fs;` | |
| 139–147 | `fn setup() -> (TempDir, TempDir, Notebook)` | Makes a throwaway "home" folder and a throwaway repo (with a `.git` folder and `src/deep` inside) using the `tempfile` crate. Returning the `TempDir`s keeps them alive; when the test ends they're dropped and deleted. Tests never touch your real `~/.devnotes`. |
| 149–159 | `subfolders_resolve_to_git_root_and_persist` | Opens `repo/src/deep`, adds a note, re-opens `repo`, and checks the note is there: subfolders map to the git root. It also checks the default is central mode and that no file was written inside the repo. |
| 161–172 | `projects_are_isolated` | Adds a note to project A, then one to project B **by path** while A is current. Checks that A is still current with 1 note, that B has its own note, and that 2 separate files exist. This is exactly the "two VS Code windows" case. |
| 174–190 | `toggle_edit_delete_clear` | Exercises each edit: toggle, then the open count; edit trims whitespace; clear-done removes ticked ones; deleting a missing id fails; and after deleting, the next id is **3**, not reused. |
| 192–207 | `move_to_repo_and_back` | Moves notes into the repo and checks `.devnotes.json` exists **and contains no `"root"` key** (no leaked local path). Re-opens and checks mode and root are worked out correctly, then moves back and checks the repo file is gone and the notes survived. |
| 209–214 | `empty_text_rejected_and_no_project_errors` | With no project open, adding (without a path) and toggling both fail cleanly instead of panicking. |
| 216–221 | `token_is_stable` | The token is 48 hex characters and the same on a second call (it's read back from the file, not regenerated). |
| 222 | `}` | |

Run them with `cargo test -p devnotes-core`.
