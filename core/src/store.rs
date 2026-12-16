use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// File name used when a project keeps its notes inside the repo.
pub const REPO_FILE: &str = ".devnotes.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub id: u64,
    pub text: String,
    pub done: bool,
    /// Unix seconds.
    pub created_at: u64,
    /// Optional "file:line" the note was taken from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StorageMode {
    /// ~/.devnotes/projects/<name>-<hash>.json — keeps repos clean.
    Central,
    /// <repo>/.devnotes.json — travels with the code (commit or gitignore it).
    Repo,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectNotes {
    /// Canonical project root (git root when there is one). Not written to
    /// in-repo files, so teammates don't get each other's local paths.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub root: String,
    /// Display name (folder name).
    pub name: String,
    pub notes: Vec<Note>,
    #[serde(default)]
    pub next_id: u64,
    /// Not persisted: derived from where the file was found.
    #[serde(skip, default = "default_mode")]
    pub mode: StorageMode,
}

fn default_mode() -> StorageMode {
    StorageMode::Central
}

impl ProjectNotes {
    pub fn open_count(&self) -> usize {
        self.notes.iter().filter(|n| !n.done).count()
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Resolve any path inside a codebase to its project root: the nearest
/// ancestor containing `.git`, otherwise the path itself.
pub fn project_root(path: &Path) -> io::Result<PathBuf> {
    let p = fs::canonicalize(path)?;
    let start = if p.is_file() {
        p.parent().map(Path::to_path_buf).unwrap_or(p.clone())
    } else {
        p.clone()
    };
    let mut cur = Some(start.as_path());
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return Ok(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    Ok(start)
}

/// Stable 64-bit FNV-1a, so central file names don't change between builds.
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect();
    if s.is_empty() { "project".into() } else { s }
}

/// App-wide preferences, kept in `~/.devnotes/settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Hide the note when no editor window is focused (and the note itself
    /// isn't either), and bring it back when the editor is.
    pub hide_when_unfocused: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { hide_when_unfocused: true }
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    base: PathBuf,
}

impl Store {
    /// Store rooted at `~/.devnotes`.
    pub fn default_location() -> io::Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;
        Self::new(home.join(".devnotes"))
    }

    pub fn new(base: impl Into<PathBuf>) -> io::Result<Self> {
        let base = base.into();
        fs::create_dir_all(base.join("projects"))?;
        Ok(Self { base })
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    fn central_path(&self, root: &Path) -> PathBuf {
        let root_s = root.to_string_lossy();
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.base
            .join("projects")
            .join(format!("{}-{:016x}.json", sanitize(&name), fnv1a(&root_s)))
    }

    fn repo_path(root: &Path) -> PathBuf {
        root.join(REPO_FILE)
    }

    /// Load notes for the project containing `path` (creating an empty set
    /// if none exist yet). The in-repo file wins if present.
    pub fn load(&self, path: &Path) -> io::Result<ProjectNotes> {
        let root = project_root(path)?;
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        let (file, mode) = if Self::repo_path(&root).exists() {
            (Self::repo_path(&root), StorageMode::Repo)
        } else {
            (self.central_path(&root), StorageMode::Central)
        };
        let mut pn = if file.exists() {
            let data = fs::read_to_string(&file)?;
            serde_json::from_str::<ProjectNotes>(&data)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", file.display())))?
        } else {
            ProjectNotes { root: String::new(), name: String::new(), notes: vec![], next_id: 1, mode }
        };
        // Root/name always reflect where we are now (repo may have moved).
        pn.root = root.to_string_lossy().into_owned();
        pn.name = name;
        pn.mode = mode;
        let max_id = pn.notes.iter().map(|n| n.id).max().unwrap_or(0);
        if pn.next_id <= max_id {
            pn.next_id = max_id + 1;
        }
        Ok(pn)
    }

    fn file_for(&self, pn: &ProjectNotes) -> PathBuf {
        let root = Path::new(&pn.root);
        match pn.mode {
            StorageMode::Repo => Self::repo_path(root),
            StorageMode::Central => self.central_path(root),
        }
    }

    /// Atomically write notes to wherever `pn.mode` says they live.
    pub fn save(&self, pn: &ProjectNotes) -> io::Result<()> {
        let file = self.file_for(pn);
        let tmp = file.with_extension("json.tmp");
        let data = if pn.mode == StorageMode::Repo {
            let mut portable = pn.clone();
            portable.root.clear();
            serde_json::to_string_pretty(&portable)
        } else {
            serde_json::to_string_pretty(pn)
        }
        .map_err(io::Error::other)?;
        fs::write(&tmp, data + "\n")?;
        fs::rename(&tmp, &file)
    }

    /// Move a project's notes between the central store and the repo.
    pub fn set_mode(&self, pn: &mut ProjectNotes, mode: StorageMode) -> io::Result<()> {
        if pn.mode == mode {
            return Ok(());
        }
        let old = self.file_for(pn);
        pn.mode = mode;
        self.save(pn)?;
        if old.exists() {
            fs::remove_file(old)?;
        }
        Ok(())
    }

    /// Shared secret editor plugins must present. Created on first use,
    /// readable only by the current user.
    pub fn token(&self) -> io::Result<String> {
        let path = self.base.join("token");
        if let Ok(t) = fs::read_to_string(&path) {
            let t = t.trim().to_string();
            if t.len() >= 32 {
                return Ok(t);
            }
        }
        let mut bytes = [0u8; 24];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        fs::write(&path, &token)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(token)
    }

    /// Read settings; a missing or unreadable file gives the defaults.
    pub fn settings(&self) -> Settings {
        fs::read_to_string(self.base.join("settings.json"))
            .ok()
            .and_then(|d| serde_json::from_str(&d).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        let data = serde_json::to_string_pretty(s).map_err(io::Error::other)?;
        let path = self.base.join("settings.json");
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, data + "\n")?;
        fs::rename(&tmp, &path)
    }

    /// Record the port so plugins can find the app.
    pub fn write_port(&self, port: u16) -> io::Result<()> {
        fs::write(self.base.join("port"), port.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path()).unwrap();
        assert!(store.settings().hide_when_unfocused);
        store.save_settings(&Settings { hide_when_unfocused: false }).unwrap();
        assert!(!store.settings().hide_when_unfocused);
        // Unknown/missing fields fall back to defaults.
        fs::write(dir.path().join("settings.json"), "{}").unwrap();
        assert!(store.settings().hide_when_unfocused);
    }
}
