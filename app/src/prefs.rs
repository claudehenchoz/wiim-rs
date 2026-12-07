//! What the app remembers between runs: the room that was open last.
//!
//! One small file in the user's config folder (`%APPDATA%\wiim-rs`, `~/Library/Application
//! Support/wiim-rs` or `~/.config/wiim-rs`). Losing it only costs the remembered room, so
//! every error here is ignored.

use std::path::PathBuf;

const FOLDER: &str = "wiim-rs";
const LAST_ROOM: &str = "last-room";

fn folder() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))?
    };
    Some(base.join(FOLDER))
}

/// The id of the room that was open when the app last ran.
pub fn last_room() -> Option<String> {
    let text = std::fs::read_to_string(folder()?.join(LAST_ROOM)).ok()?;
    let id = text.trim();
    (!id.is_empty()).then(|| id.to_string())
}

/// Remember `id` as the open room.
pub fn set_last_room(id: &str) {
    let Some(folder) = folder() else {
        return;
    };
    if std::fs::create_dir_all(&folder).is_ok() {
        let _ = std::fs::write(folder.join(LAST_ROOM), id);
    }
}
