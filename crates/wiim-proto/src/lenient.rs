//! LinkPlay firmware is inconsistent about JSON types: numbers often arrive as strings,
//! and track metadata is hex-encoded UTF-8. These helpers deserialize defensively.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Accepts `"12"`, `12`, `12.0`, `""` or missing; anything unparsable becomes `None`.
pub fn opt_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s
            .trim()
            .parse::<i64>()
            .ok()
            .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
        Value::Bool(b) => Some(b as i64),
        _ => None,
    })
}

/// Any scalar rendered as a string; missing/null become an empty string.
pub fn string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

/// Hex-encoded UTF-8 (as used by `getPlayerStatus` Title/Artist/Album). Falls back to the
/// raw value when it is not valid hex, since some firmware sends plain text.
pub fn hex_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let raw = string(d)?;
    let text = decode_hex_text(&raw);
    Ok(if is_placeholder(&text) {
        String::new()
    } else {
        text
    })
}

/// Firmware placeholders for "no value".
pub fn is_placeholder(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "" | "unknown" | "unknow" | "un_known" | "none" | "null"
    )
}

/// Like [`string`], but firmware placeholders such as `unknow` become empty.
pub fn meta_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = string(d)?;
    Ok(if is_placeholder(&s) { String::new() } else { s })
}

pub fn decode_hex_text(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || !t.len().is_multiple_of(2) || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return raw.to_string();
    }
    match hex::decode(t) {
        Ok(bytes) => String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()),
        Err(_) => raw.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_hex_titles() {
        assert_eq!(decode_hex_text("48656c6c6f"), "Hello");
        assert_eq!(decode_hex_text("C3A9"), "é");
        assert_eq!(decode_hex_text("Unknown"), "Unknown");
        assert_eq!(decode_hex_text(""), "");
    }
}
