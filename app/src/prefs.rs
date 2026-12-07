//! What the app remembers between runs: the room that was open last, and the rooms it
//! knew, so they are on screen before the network has answered.
//!
//! Small files in the user's config folder (`%APPDATA%\wiim-rs`, `~/Library/Application
//! Support/wiim-rs` or `~/.config/wiim-rs`). Losing it only costs the remembered room, so
//! every error here is ignored.

use std::net::IpAddr;
use std::path::PathBuf;
use wiim_proto::DeviceStatus;

const FOLDER: &str = "wiim-rs";
const LAST_ROOM: &str = "last-room";
const ROOMS: &str = "rooms.json";

/// A room as it was when the app last saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub ip: IpAddr,
    /// Which endpoint answered (see `wiim_proto::Client::with_endpoint`).
    pub endpoint: Option<usize>,
    pub status: DeviceStatus,
}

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
    // Tests never touch the user's files.
    if cfg!(test) {
        return;
    }
    let Some(folder) = folder() else {
        return;
    };
    if std::fs::create_dir_all(&folder).is_ok() {
        let _ = std::fs::write(folder.join(LAST_ROOM), id);
    }
}

fn encode(rooms: &[Room]) -> String {
    let list: Vec<serde_json::Value> = rooms
        .iter()
        .map(|r| {
            serde_json::json!({
                "ip": r.ip.to_string(),
                "endpoint": r.endpoint,
                "status": r.status,
            })
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// Entries that don't parse are skipped: a damaged file costs only the head start.
fn decode(text: &str) -> Vec<Room> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    list.into_iter()
        .filter_map(|v| {
            Some(Room {
                ip: v.get("ip")?.as_str()?.parse().ok()?,
                endpoint: v
                    .get("endpoint")
                    .and_then(serde_json::Value::as_u64)
                    .map(|e| e as usize),
                status: serde_json::from_value(v.get("status")?.clone()).ok()?,
            })
        })
        .collect()
}

/// The rooms known when the app last ran.
pub fn rooms() -> Vec<Room> {
    folder()
        .and_then(|f| std::fs::read_to_string(f.join(ROOMS)).ok())
        .map(|text| decode(&text))
        .unwrap_or_default()
}

/// Remember `rooms`. The file is written on its own thread, off the UI.
pub fn set_rooms(rooms: &[Room]) {
    if cfg!(test) {
        return;
    }
    let Some(folder) = folder() else {
        return;
    };
    let text = encode(rooms);
    std::thread::spawn(move || {
        if std::fs::create_dir_all(&folder).is_ok() {
            let _ = std::fs::write(folder.join(ROOMS), text);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(n: u8, name: &str) -> Room {
        Room {
            ip: IpAddr::from([192, 0, 2, n]),
            endpoint: Some(0),
            status: DeviceStatus {
                device_name: name.into(),
                uuid: format!("uuid-{n}"),
                project: "WiiM_AMP".into(),
                group: Some(0),
                ..DeviceStatus::default()
            },
        }
    }

    #[test]
    fn rooms_survive_a_round_trip() {
        let rooms = vec![room(1, "Kitchen"), room(2, "Living room")];
        assert_eq!(decode(&encode(&rooms)), rooms);
    }

    #[test]
    fn a_damaged_file_is_ignored() {
        assert!(decode("").is_empty());
        assert!(decode("{not json").is_empty());
        assert!(decode(r#"{"ip":"192.0.2.1"}"#).is_empty());
        // One bad entry doesn't cost the good one.
        let text = format!(
            r#"[{{"ip":"nowhere","status":{{}}}},{}]"#,
            encode(&[room(1, "Kitchen")]).trim_matches(['[', ']'])
        );
        assert_eq!(decode(&text), vec![room(1, "Kitchen")]);
    }
}
