//! Run the DevNotes API without the GUI and log what plugins send.
//! Handy for debugging an editor plugin:  cargo run -p devnotes-core --example headless
use devnotes_core::{server, Notebook, ProjectNotes, Store, DEFAULT_PORT};
use std::sync::Arc;

struct Log;
impl server::Hooks for Log {
    fn project_opened(&self, n: &ProjectNotes, editor: Option<&str>) {
        println!("open  {} ({} open) from {}", n.root, n.open_count(), editor.unwrap_or("?"));
    }
    fn notes_changed(&self, n: &ProjectNotes) {
        println!("notes {}: {:?}", n.name, n.notes.iter().map(|x| &x.text).collect::<Vec<_>>());
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let store = match std::env::var("DEVNOTES_HOME") {
        Ok(d) => Store::new(d)?,
        Err(_) => Store::default_location()?,
    };
    let token = store.token()?;
    let port = std::env::var("DEVNOTES_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
    let l = server::bind(port).await?;
    store.write_port(port)?;
    println!("listening on 127.0.0.1:{port}");
    server::serve(l, Arc::new(Notebook::new(store)), Arc::new(Log), token).await
}
