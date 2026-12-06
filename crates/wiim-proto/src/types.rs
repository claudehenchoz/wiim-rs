//! Typed views of the JSON documents returned by the HTTP API.
//!
//! Field names follow the firmware. Unknown fields are ignored; every field is optional
//! because the set varies across models and firmware versions.

use crate::lenient;
use serde::{Deserialize, Serialize};

/// `getStatusEx`: device identity, firmware and network state.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct DeviceStatus {
    #[serde(rename = "DeviceName", deserialize_with = "lenient::string")]
    pub device_name: String,
    #[serde(rename = "GroupName", deserialize_with = "lenient::string")]
    pub group_name: String,
    #[serde(deserialize_with = "lenient::string")]
    pub uuid: String,
    /// Firmware project identifier, e.g. `WiiM_Pro_with_gc4a`. Keys the capability tables.
    #[serde(deserialize_with = "lenient::string")]
    pub project: String,
    #[serde(deserialize_with = "lenient::string")]
    pub priv_prj: String,
    #[serde(deserialize_with = "lenient::string")]
    pub firmware: String,
    #[serde(rename = "Release", deserialize_with = "lenient::string")]
    pub release: String,
    #[serde(deserialize_with = "lenient::string")]
    pub hardware: String,
    #[serde(rename = "MAC", deserialize_with = "lenient::string")]
    pub mac: String,
    /// The device's own setup hotspot name (not the network it joined; see [`Self::essid`]).
    #[serde(deserialize_with = "lenient::string")]
    pub ssid: String,
    /// Wi-Fi network the device is connected to (hex-encoded by firmware, decoded here).
    #[serde(deserialize_with = "lenient::hex_string")]
    pub essid: String,
    #[serde(rename = "wlanFreq", deserialize_with = "lenient::opt_i64")]
    pub wlan_freq: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub eth0: String,
    #[serde(rename = "RSSI", deserialize_with = "lenient::opt_i64")]
    pub rssi: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub apcli0: String,
    #[serde(deserialize_with = "lenient::string")]
    pub eth2: String,
    #[serde(rename = "internet", deserialize_with = "lenient::opt_i64")]
    pub internet: Option<i64>,
    /// `0` = standalone/master, `1` = slave in a multiroom group.
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub group: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub master_uuid: String,
    #[serde(deserialize_with = "lenient::string")]
    pub master_ip: String,
    #[serde(rename = "VersionUpdate", deserialize_with = "lenient::opt_i64")]
    pub version_update: Option<i64>,
    #[serde(rename = "NewVer", deserialize_with = "lenient::string")]
    pub new_version: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub preset_key: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub mcu_ver: String,
    #[serde(deserialize_with = "lenient::string")]
    pub language: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub max_volume: Option<i64>,
    /// `1` when voice prompts are enabled.
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub prompt_status: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub power_mode: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub temperature_cpu: Option<i64>,
    /// Device-local date `YYYY:MM:DD` and time `HH:MM:SS`.
    #[serde(deserialize_with = "lenient::string")]
    pub date: String,
    #[serde(deserialize_with = "lenient::string")]
    pub time: String,
    #[serde(rename = "EQ_support", deserialize_with = "lenient::string")]
    pub eq_support: String,
}

impl DeviceStatus {
    pub fn is_slave(&self) -> bool {
        self.group == Some(1)
    }
    /// Connected over Ethernet rather than Wi-Fi.
    pub fn is_wired(&self) -> bool {
        let valid = |s: &str| !s.is_empty() && s != "0.0.0.0";
        (valid(&self.eth0) || valid(&self.eth2)) && !valid(&self.apcli0)
    }

    /// Human-readable connection summary, e.g. `Wi-Fi "Home" · -60 dBm · 5 GHz`.
    pub fn connection_summary(&self) -> String {
        if self.is_wired() {
            return "Ethernet".into();
        }
        let mut parts = vec![if self.essid.is_empty() {
            "Wi-Fi".to_string()
        } else {
            format!("Wi-Fi \"{}\"", self.essid)
        }];
        if let Some(r) = self.rssi.filter(|r| *r != 0) {
            parts.push(format!("{r} dBm"));
        }
        if let Some(f) = self.wlan_freq.filter(|f| *f > 0) {
            parts.push(if f >= 5000 {
                "5 GHz".into()
            } else {
                "2.4 GHz".into()
            });
        }
        parts.join(" · ")
    }

    /// Best-effort LAN address as reported by the device itself.
    pub fn reported_ip(&self) -> Option<&str> {
        [self.apcli0.as_str(), self.eth0.as_str(), self.eth2.as_str()]
            .into_iter()
            .find(|s| !s.is_empty() && *s != "0.0.0.0")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum PlaybackState {
    Playing,
    Paused,
    #[default]
    Stopped,
    Loading,
}

impl PlaybackState {
    fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "play" | "playing" => Self::Playing,
            "pause" | "paused" => Self::Paused,
            "load" | "loading" | "buffering" => Self::Loading,
            _ => Self::Stopped,
        }
    }
}

/// `getPlayerStatus`: transport state. Title/Artist/Album are hex-decoded.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct PlayerStatus {
    /// `0` = master/standalone, `1` = slave.
    #[serde(rename = "type", deserialize_with = "lenient::opt_i64")]
    pub kind: Option<i64>,
    /// Current play mode / source code (see [`crate::PlaySource::from_mode`]).
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub mode: Option<i64>,
    #[serde(rename = "loop", deserialize_with = "lenient::opt_i64")]
    pub loop_mode: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub eq: Option<i64>,
    #[serde(rename = "status", deserialize_with = "lenient::string")]
    pub status_raw: String,
    /// Position in milliseconds.
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub curpos: Option<i64>,
    /// Track length in milliseconds.
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub totlen: Option<i64>,
    #[serde(rename = "Title", deserialize_with = "lenient::hex_string")]
    pub title: String,
    #[serde(rename = "Artist", deserialize_with = "lenient::hex_string")]
    pub artist: String,
    #[serde(rename = "Album", deserialize_with = "lenient::hex_string")]
    pub album: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub plicount: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub plicurr: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub vol: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub mute: Option<i64>,
}

impl PlayerStatus {
    pub fn state(&self) -> PlaybackState {
        PlaybackState::parse(&self.status_raw)
    }
    pub fn volume(&self) -> u8 {
        self.vol.unwrap_or(0).clamp(0, 100) as u8
    }
    pub fn is_muted(&self) -> bool {
        self.mute == Some(1)
    }
    pub fn source(&self) -> crate::PlaySource {
        crate::PlaySource::from_mode(self.mode.unwrap_or(0))
    }
}

/// `getMetaInfo`: richer metadata including album art and stream format.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct MetaInfo {
    #[serde(rename = "metaData")]
    pub meta: MetaData,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct MetaData {
    #[serde(deserialize_with = "lenient::meta_string")]
    pub album: String,
    #[serde(deserialize_with = "lenient::meta_string")]
    pub title: String,
    #[serde(deserialize_with = "lenient::meta_string")]
    pub artist: String,
    #[serde(rename = "albumArtURI", deserialize_with = "lenient::meta_string")]
    pub album_art_uri: String,
    #[serde(rename = "sampleRate", deserialize_with = "lenient::string")]
    pub sample_rate: String,
    #[serde(rename = "bitDepth", deserialize_with = "lenient::string")]
    pub bit_depth: String,
    #[serde(rename = "bitRate", deserialize_with = "lenient::string")]
    pub bit_rate: String,
}

impl MetaData {
    /// Album-art URL if the device reported a usable one.
    pub fn art_url(&self) -> Option<&str> {
        let u = self.album_art_uri.trim();
        u.starts_with("http").then_some(u)
    }
}

/// `getPresetInfo`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct PresetList {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub preset_num: Option<i64>,
    pub preset_list: Vec<Preset>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Preset {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub number: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(deserialize_with = "lenient::string")]
    pub url: String,
    #[serde(deserialize_with = "lenient::string")]
    pub source: String,
    #[serde(deserialize_with = "lenient::string")]
    pub picurl: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_player_status_with_string_numbers_and_hex() {
        let json = r#"{"type":"0","ch":"0","mode":"10","loop":"4","eq":"0","status":"play",
            "curpos":"1234","offset_pts":"0","totlen":"200000","Title":"536f6e67",
            "Artist":"417274697374","Album":"","alarmflag":"0","plicount":"3","plicurr":"1",
            "vol":"35","mute":"0"}"#;
        let p: PlayerStatus = serde_json::from_str(json).unwrap();
        assert_eq!(p.state(), PlaybackState::Playing);
        assert_eq!(p.title, "Song");
        assert_eq!(p.artist, "Artist");
        assert_eq!(p.volume(), 35);
        assert_eq!(p.totlen, Some(200_000));
        assert!(!p.is_muted());
    }

    #[test]
    fn parses_status_ex_minimal() {
        let json = r#"{"DeviceName":"Living Room","uuid":"FF970016","project":"WiiM_Ultra",
            "firmware":"Linkplay.5.2.1","group":"0","apcli0":"192.168.1.20","RSSI":"-48"}"#;
        let s: DeviceStatus = serde_json::from_str(json).unwrap();
        assert_eq!(s.device_name, "Living Room");
        assert_eq!(s.project, "WiiM_Ultra");
        assert_eq!(s.rssi, Some(-48));
        assert!(!s.is_slave());
        assert_eq!(s.reported_ip(), Some("192.168.1.20"));
        assert_eq!(s.connection_summary(), "Wi-Fi · -48 dBm");
        let wifi: DeviceStatus = serde_json::from_str(
            r#"{"essid":"486F6D65","apcli0":"192.168.1.84","eth0":"0.0.0.0","RSSI":"-60","wlanFreq":"5240"}"#,
        )
        .unwrap();
        assert_eq!(
            wifi.connection_summary(),
            "Wi-Fi \"Home\" · -60 dBm · 5 GHz"
        );
        let wired: DeviceStatus = serde_json::from_str(
            r#"{"ssid":"WiiM Amp-0000","apcli0":"0.0.0.0","eth0":"192.168.1.80","RSSI":"0"}"#,
        )
        .unwrap();
        assert!(wired.is_wired());
        assert_eq!(wired.connection_summary(), "Ethernet");
        assert_eq!(wired.reported_ip(), Some("192.168.1.80"));
    }

    #[test]
    fn parses_presets_and_meta() {
        let p: PresetList = serde_json::from_str(
            r#"{"preset_num":2,"preset_list":[{"number":1,"name":"Radio","url":"x","source":"TuneIn","picurl":"http://a/b.jpg"}]}"#,
        )
        .unwrap();
        assert_eq!(p.preset_list[0].name, "Radio");
        let m: MetaInfo = serde_json::from_str(
            r#"{"metaData":{"album":"unknow","title":"T","artist":"R","albumArtURI":"https://x/y.jpg","sampleRate":"44100","bitDepth":"16"}}"#,
        )
        .unwrap();
        assert_eq!(m.meta.art_url(), Some("https://x/y.jpg"));
        assert_eq!(m.meta.album, "");
        let p: PlayerStatus = serde_json::from_str(r#"{"Title":"Unknown","mode":"-1"}"#).unwrap();
        assert_eq!(p.title, "");
        assert_eq!(p.source(), crate::PlaySource::Idle);
    }
}

/// `multiroom:getSlaveList` (run on a master).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct SlaveList {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub slaves: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub wmrm_version: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub surround: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub group_type: Option<i64>,
    pub slave_list: Vec<Slave>,
}

/// A group member as reported by its master.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Slave {
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(deserialize_with = "lenient::string")]
    pub uuid: String,
    #[serde(deserialize_with = "lenient::string")]
    pub ip: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub volume: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub mute: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub channel: Option<i64>,
    /// Hardware platform, e.g. `WiiMu-AmlogicA1` (not the firmware project).
    #[serde(rename = "type", deserialize_with = "lenient::string")]
    pub platform: String,
}

impl Slave {
    pub fn ip_addr(&self) -> Option<std::net::IpAddr> {
        self.ip.parse().ok()
    }
    pub fn volume(&self) -> u8 {
        self.volume.unwrap_or(0).clamp(0, 100) as u8
    }
    pub fn is_muted(&self) -> bool {
        self.mute == Some(1)
    }
    pub fn channel(&self) -> crate::Channel {
        crate::Channel::from_code(self.channel.unwrap_or(0))
    }
}

/// `multiroom:getnamegrouplist`: saved ("persistent") groups stored on a master.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct NameGroupList {
    pub grouplist: Vec<NameGroup>,
    #[serde(deserialize_with = "lenient::string")]
    pub current_group_id: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct NameGroup {
    #[serde(deserialize_with = "lenient::string")]
    pub group_name: String,
    #[serde(deserialize_with = "lenient::string")]
    pub group_id: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub group_type: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub channel: Option<i64>,
    pub slavelist: Vec<NameGroupMember>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct NameGroupMember {
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(deserialize_with = "lenient::string")]
    pub uuid: String,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub channel: Option<i64>,
}

#[cfg(test)]
mod multiroom_tests {
    use super::*;

    #[test]
    fn parses_empty_and_populated_slave_lists() {
        let empty: SlaveList = serde_json::from_str(
            r#"{ "slaves": 0, "wmrm_version": "4.3", "surround": 0, "group_type": -1 }"#,
        )
        .unwrap();
        assert_eq!(empty.slaves, Some(0));
        assert!(empty.slave_list.is_empty());

        let full: SlaveList = serde_json::from_str(
            r#"{"slaves":1,"wmrm_version":"4.3","slave_list":[{"name":"Kitchen","uuid":"FF98","ip":"192.168.1.84",
               "version":"4.3","type":"AudioPro_A10MKII_WiiM","channel":1,"volume":"25","mute":0}]}"#,
        )
        .unwrap();
        let s = &full.slave_list[0];
        assert_eq!(s.ip_addr(), Some("192.168.1.84".parse().unwrap()));
        assert_eq!(s.volume(), 25);
        assert_eq!(s.channel(), crate::Channel::Left);
    }

    #[test]
    fn parses_name_groups() {
        // shape captured from a WiiM Amp (firmware 5.2, wmrm 4.3)
        let g: NameGroupList = serde_json::from_str(
            r#"{ "grouplist": [ { "group_name": "Living room + 1", "group_id": "F473-A903",
                "group_type": 1, "channel": -1, "update_time": "1758962748",
                "slavelist": [ { "name": "Kitchen", "uuid": "FF98", "channel": -1 } ] } ],
                "current_group_id": "" }"#,
        )
        .unwrap();
        assert_eq!(g.grouplist[0].slavelist[0].name, "Kitchen");
        assert_eq!(g.current_group_id, "");
    }
}
