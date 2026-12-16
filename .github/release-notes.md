## Install (macOS 11+, Intel or Apple Silicon)

1. Download the `.dmg` below, open it, and drag **DevNotes** into **Applications**.
2. Open DevNotes. The app isn't notarized yet, so macOS blocks it the first time:
   **System Settings → Privacy & Security → Open Anyway**. If macOS says the app
   is "damaged", run `xattr -dr com.apple.quarantine /Applications/DevNotes.app`.
3. Download the `.vsix` and install the editor extension:
   `code --install-extension devnotes-*.vsix` (Cursor / Windsurf: drag it into the
   Extensions view), then reload the editor window.

Found a bug or have feedback? [Open an issue](https://github.com/FrankChinedu/devnotes/issues/new/choose).
