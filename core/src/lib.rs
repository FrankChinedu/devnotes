//! DevNotes core: per-codebase sticky notes.
//!
//! - [`store`]: where notes live on disk (central store or an in-repo file).
//! - [`notebook`]: thread-safe operations on the currently open project.
//! - [`server`]: a token-protected localhost HTTP API that editor plugins call.

pub mod notebook;
pub mod server;
pub mod store;

pub use notebook::Notebook;
pub use store::{Note, ProjectNotes, Settings, Store, StorageMode};

/// Default port the desktop app listens on (127.0.0.1 only).
pub const DEFAULT_PORT: u16 = 47821;
/// Header editor plugins must send with the shared token.
pub const TOKEN_HEADER: &str = "x-devnotes-token";
