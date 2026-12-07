//! Bluetooth output: pair the device with Bluetooth headphones or a speaker, as the WiiM
//! Home app's "Bluetooth" audio output does (`FragBTSpeakersSetting`, `fh1`, 3.6.14).
//!
//! Scan with `startbtdiscovery:3`, then poll `getbtdiscoveryresult` until `scan_status` is 4.
//! The app lists only devices whose `role` is "Audio Sink". It connects with
//! `connectbta2dpsynk:<address>` and disconnects with `disconnectbta2dpsynk:<address>`.
//! `getbthistory` lists the devices paired before, and `delbthistory:<address>` forgets one.

use crate::lenient;
use serde::{Deserialize, Serialize};

/// `scan_status` once a scan has finished.
pub const SCAN_DONE: i64 = 4;
/// The role of a device that can play the WiiM's sound.
pub const AUDIO_SINK: &str = "Audio Sink";

/// `getbtdiscoveryresult` and `getbthistory`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct BtList {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub num: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub scan_status: Option<i64>,
    pub list: Vec<BtDevice>,
}

impl BtList {
    pub fn scan_done(&self) -> bool {
        self.scan_status == Some(SCAN_DONE)
    }

    /// Devices that can play sound (headphones, speakers).
    pub fn sinks(&self) -> impl Iterator<Item = &BtDevice> {
        self.list.iter().filter(|d| d.is_sink())
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct BtDevice {
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    /// The Bluetooth address.
    #[serde(rename = "ad", deserialize_with = "lenient::string")]
    pub address: String,
    /// 1 while connected.
    #[serde(rename = "ct", deserialize_with = "lenient::opt_i64")]
    pub connected: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub role: String,
}

impl BtDevice {
    pub fn is_connected(&self) -> bool {
        self.connected == Some(1)
    }

    /// History entries may have no role; treat them as sinks, as the app shows them.
    pub fn is_sink(&self) -> bool {
        self.role.is_empty() || self.role == AUDIO_SINK
    }
}

/// `getbtstatus`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct BtStatus {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub status: Option<i64>,
    pub a2dp_sink: BtLink,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct BtLink {
    #[serde(deserialize_with = "lenient::string")]
    pub link_state: String,
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scan_results() {
        let l: BtList = serde_json::from_str(
            r#"{ "num": 2, "scan_status": 4, "list": [
                { "name": "Desk Headphones", "ad": "00:11:22:33:44:55", "ct": 0, "role": "Audio Sink" },
                { "name": "Phone", "ad": "66:77:88:99:AA:BB", "ct": 0, "role": "Audio Source" } ] }"#,
        )
        .unwrap();
        assert!(l.scan_done());
        let sinks: Vec<_> = l.sinks().collect();
        assert_eq!(sinks.len(), 1);
        assert_eq!(sinks[0].address, "00:11:22:33:44:55");
        assert!(!sinks[0].is_connected());
        let empty: BtList = serde_json::from_str(r#"{ "num": 0, "scan_status": 0 }"#).unwrap();
        assert!(empty.list.is_empty() && !empty.scan_done());
    }

    #[test]
    fn parses_status() {
        let s: BtStatus = serde_json::from_str(
            r#"{ "status": 6, "server": 68, "a2dp_sink": { "pairing": 0, "link_state": "disconnected", "name": "" } }"#,
        )
        .unwrap();
        assert_eq!(s.a2dp_sink.link_state, "disconnected");
    }
}
