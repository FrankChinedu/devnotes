use crate::store::{now_secs, Note, ProjectNotes, StorageMode, Store};
use std::io;
use std::path::Path;
use std::sync::Mutex;

/// The app's single source of truth: the store plus whichever project is
/// currently in front of the user. All mutations go through here so the
/// GUI and the HTTP API never race each other on disk.
pub struct Notebook {
    store: Store,
    current: Mutex<Option<ProjectNotes>>,
}

fn not_found(id: u64) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("note {id} not found"))
}

fn no_project() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "no project is open")
}

impl Notebook {
    pub fn new(store: Store) -> Self {
        Self { store, current: Mutex::new(None) }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn current(&self) -> Option<ProjectNotes> {
        self.current.lock().unwrap().clone()
    }

    /// Make the project containing `path` current (always re-read from disk,
    /// so a `git pull` of an in-repo notes file is picked up).
    pub fn open(&self, path: &Path) -> io::Result<ProjectNotes> {
        let pn = self.store.load(path)?;
        *self.current.lock().unwrap() = Some(pn.clone());
        Ok(pn)
    }

    /// Add a note to the project containing `path`, or to the current
    /// project when `path` is None. Doesn't change which project is current.
    pub fn add(&self, path: Option<&Path>, text: &str, source: Option<String>) -> io::Result<ProjectNotes> {
        let text = text.trim();
        if text.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "note text is empty"));
        }
        let mut cur = self.current.lock().unwrap();
        let target_root = match path {
            Some(p) => Some(crate::store::project_root(p)?.to_string_lossy().into_owned()),
            None => None,
        };
        let is_current = match (&target_root, cur.as_ref()) {
            (None, Some(_)) => true,
            (Some(r), Some(c)) => *r == c.root,
            _ => false,
        };
        let mut pn = if is_current {
            cur.clone().unwrap()
        } else {
            match path {
                Some(p) => self.store.load(p)?,
                None => return Err(no_project()),
            }
        };
        let id = pn.next_id.max(1);
        pn.next_id = id + 1;
        pn.notes.push(Note { id, text: text.to_string(), done: false, created_at: now_secs(), source });
        self.store.save(&pn)?;
        if is_current {
            *cur = Some(pn.clone());
        }
        Ok(pn)
    }

    fn mutate_current(&self, f: impl FnOnce(&mut ProjectNotes) -> io::Result<()>) -> io::Result<ProjectNotes> {
        let mut cur = self.current.lock().unwrap();
        let pn = cur.as_mut().ok_or_else(no_project)?;
        let mut next = pn.clone();
        f(&mut next)?;
        self.store.save(&next)?;
        *pn = next.clone();
        Ok(next)
    }

    pub fn toggle(&self, id: u64) -> io::Result<ProjectNotes> {
        self.mutate_current(|pn| {
            let n = pn.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| not_found(id))?;
            n.done = !n.done;
            Ok(())
        })
    }

    pub fn edit(&self, id: u64, text: &str) -> io::Result<ProjectNotes> {
        let text = text.trim().to_string();
        self.mutate_current(|pn| {
            if text.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "note text is empty"));
            }
            let n = pn.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| not_found(id))?;
            n.text = text;
            Ok(())
        })
    }

    pub fn delete(&self, id: u64) -> io::Result<ProjectNotes> {
        self.mutate_current(|pn| {
            let before = pn.notes.len();
            pn.notes.retain(|n| n.id != id);
            if pn.notes.len() == before {
                return Err(not_found(id));
            }
            Ok(())
        })
    }

    pub fn clear_done(&self) -> io::Result<ProjectNotes> {
        self.mutate_current(|pn| {
            pn.notes.retain(|n| !n.done);
            Ok(())
        })
    }

    pub fn set_mode(&self, mode: StorageMode) -> io::Result<ProjectNotes> {
        let mut cur = self.current.lock().unwrap();
        let pn = cur.as_mut().ok_or_else(no_project)?;
        self.store.set_mode(pn, mode)?;
        Ok(pn.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup() -> (tempfile::TempDir, tempfile::TempDir, Notebook) {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        fs::create_dir(repo.path().join(".git")).unwrap();
        fs::create_dir_all(repo.path().join("src/deep")).unwrap();
        let nb = Notebook::new(Store::new(home.path()).unwrap());
        (home, repo, nb)
    }

    #[test]
    fn subfolders_resolve_to_git_root_and_persist() {
        let (_h, repo, nb) = setup();
        nb.open(&repo.path().join("src/deep")).unwrap();
        nb.add(None, "create production template", None).unwrap();
        let pn = nb.open(repo.path()).unwrap();
        assert_eq!(pn.notes.len(), 1);
        assert_eq!(pn.notes[0].text, "create production template");
        assert_eq!(pn.mode, StorageMode::Central);
        assert!(!repo.path().join(".devnotes.json").exists());
    }

    #[test]
    fn projects_are_isolated() {
        let (h, repo, nb) = setup();
        let other = tempfile::tempdir().unwrap();
        nb.open(repo.path()).unwrap();
        nb.add(None, "a", None).unwrap();
        // Adding to another project doesn't switch the current one.
        nb.add(Some(other.path()), "b", None).unwrap();
        assert_eq!(nb.current().unwrap().notes.len(), 1);
        assert_eq!(nb.open(other.path()).unwrap().notes[0].text, "b");
        assert_eq!(fs::read_dir(h.path().join("projects")).unwrap().count(), 2);
    }

    #[test]
    fn toggle_edit_delete_clear() {
        let (_h, repo, nb) = setup();
        nb.open(repo.path()).unwrap();
        nb.add(None, "one", None).unwrap();
        nb.add(None, "two", Some("src/main.rs:10".into())).unwrap();
        let pn = nb.toggle(1).unwrap();
        assert!(pn.notes[0].done);
        assert_eq!(pn.open_count(), 1);
        nb.edit(2, "  two!  ").unwrap();
        assert_eq!(nb.current().unwrap().notes[1].text, "two!");
        assert_eq!(nb.clear_done().unwrap().notes.len(), 1);
        assert!(nb.delete(99).is_err());
        assert!(nb.delete(2).unwrap().notes.is_empty());
        // ids keep increasing after deletes
        assert_eq!(nb.add(None, "three", None).unwrap().notes[0].id, 3);
    }

    #[test]
    fn move_to_repo_and_back() {
        let (_h, repo, nb) = setup();
        nb.open(repo.path()).unwrap();
        nb.add(None, "shared with team", None).unwrap();
        nb.set_mode(StorageMode::Repo).unwrap();
        let raw = fs::read_to_string(repo.path().join(".devnotes.json")).unwrap();
        assert!(!raw.contains("\"root\""), "repo file must not embed local paths: {raw}");
        let pn = nb.open(repo.path()).unwrap();
        assert_eq!(pn.mode, StorageMode::Repo);
        assert_eq!(pn.notes.len(), 1);
        assert_eq!(pn.root, fs::canonicalize(repo.path()).unwrap().to_string_lossy());
        nb.set_mode(StorageMode::Central).unwrap();
        assert!(!repo.path().join(".devnotes.json").exists());
        assert_eq!(nb.open(repo.path()).unwrap().notes.len(), 1);
    }

    #[test]
    fn empty_text_rejected_and_no_project_errors() {
        let (_h, _repo, nb) = setup();
        assert!(nb.add(None, "x", None).is_err());
        assert!(nb.toggle(1).is_err());
    }

    #[test]
    fn token_is_stable() {
        let (_h, _r, nb) = setup();
        let a = nb.store().token().unwrap();
        assert_eq!(a.len(), 48);
        assert_eq!(a, nb.store().token().unwrap());
    }
}
