//! Per-model capability gating, driven by the tables shipped inside WiiM Home
//! (`assets/device_settings_config.json` and `assets/device_config_info.json`).
//!
//! Each settings entry lists `supportProduct` (allow-list; empty means "all") and
//! `unSupportProduct` (deny-list). Entries are keyed by the firmware `project` string from
//! `getStatusEx`; a few legacy Audio Pro entries use the marketing device name instead, so we
//! match either.

use serde::Deserialize;
use std::sync::LazyLock;

const SETTINGS_JSON: &str = include_str!("../data/device_settings_config.json");
const DEVICES_JSON: &str = include_str!("../data/device_config_info.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingType {
    Rename,
    DeviceInfo,
    Alarm,
    Preset,
    NetworkStatus,
    StandbyMode,
    Remote,
    ScreenSettings,
    Eq,
    RoomCorrection,
    DynamicBass,
    HighPassFilter,
    AudioSettings,
    GroupAudioDelay,
    AudioOutput,
    AudioInput,
    Subwoofer,
    WirelessSub,
    AddSubwoofer,
    SyncAudio,
    SurroundAudio,
    HeightAudio,
    AlexaSettings,
    ChromecastAudio,
    Squeezelite,
    HiPlay,
    QPlay3,
    EnableTheater,
    CenterSetup,
    SurroundSetup,
    HeightSetup,
    StereoPairSetup,
    MoreStreamingServices,
    Trigger,
    StatusLight,
    KnobVolumeStep,
    PromptSound,
    TouchControls,
    VolumeLight,
    OverrideVolumeButtons,
    Reboot,
}

impl SettingType {
    pub const ALL: [SettingType; 41] = {
        use SettingType::*;
        [
            Rename,
            DeviceInfo,
            Alarm,
            Preset,
            NetworkStatus,
            StandbyMode,
            Remote,
            ScreenSettings,
            Eq,
            RoomCorrection,
            DynamicBass,
            HighPassFilter,
            AudioSettings,
            GroupAudioDelay,
            AudioOutput,
            AudioInput,
            Subwoofer,
            WirelessSub,
            AddSubwoofer,
            SyncAudio,
            SurroundAudio,
            HeightAudio,
            AlexaSettings,
            ChromecastAudio,
            Squeezelite,
            HiPlay,
            QPlay3,
            EnableTheater,
            CenterSetup,
            SurroundSetup,
            HeightSetup,
            StereoPairSetup,
            MoreStreamingServices,
            Trigger,
            StatusLight,
            KnobVolumeStep,
            PromptSound,
            TouchControls,
            VolumeLight,
            OverrideVolumeButtons,
            Reboot,
        ]
    };

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    pub fn label(self) -> &'static str {
        use SettingType::*;
        match self {
            Rename => "Name",
            DeviceInfo => "Device info",
            Alarm => "Alarms",
            Preset => "Presets",
            NetworkStatus => "Network",
            StandbyMode => "Standby",
            Remote => "Remote control",
            ScreenSettings => "Screen",
            Eq => "EQ",
            RoomCorrection => "Room correction",
            DynamicBass => "Dynamic bass",
            HighPassFilter => "High-pass filter",
            AudioSettings => "Audio settings",
            GroupAudioDelay => "Group audio delay",
            AudioOutput => "Audio output",
            AudioInput => "Audio input",
            Subwoofer => "Subwoofer",
            WirelessSub => "Wireless subwoofer",
            AddSubwoofer => "Add WiiM Sub Pro",
            SyncAudio => "Sync audio",
            SurroundAudio => "Surround audio",
            HeightAudio => "Height audio",
            AlexaSettings => "Amazon Alexa",
            ChromecastAudio => "Chromecast built-in",
            Squeezelite => "Squeezelite",
            HiPlay => "HUAWEI HiPlay",
            QPlay3 => "TME Connect",
            EnableTheater => "Home theater",
            CenterSetup => "Center speaker",
            SurroundSetup => "Surround speakers",
            HeightSetup => "Height speakers",
            StereoPairSetup => "Stereo pair",
            MoreStreamingServices => "More streaming services",
            Trigger => "12V trigger",
            StatusLight => "Status light",
            KnobVolumeStep => "Volume steps",
            PromptSound => "Voice prompts",
            TouchControls => "Touch controls",
            VolumeLight => "Volume light",
            OverrideVolumeButtons => "Volume buttons",
            Reboot => "Restart & reset",
        }
    }

    /// Roadmap milestone where an unimplemented setting is planned.
    pub fn planned_milestone(self) -> &'static str {
        use SettingType::*;
        match self {
            Preset => "M6",
            RoomCorrection => "M9",
            Remote | AlexaSettings => "M10",
            _ => "M7",
        }
    }

    pub fn key(self) -> &'static str {
        use SettingType::*;
        match self {
            Rename => "rename",
            DeviceInfo => "deviceInfo",
            Alarm => "alarm",
            Preset => "preset",
            NetworkStatus => "networkStatus",
            StandbyMode => "standbyMode",
            Remote => "Remote",
            ScreenSettings => "screenSettings",
            Eq => "EQ",
            RoomCorrection => "roomCorrection",
            DynamicBass => "dynamicBass",
            HighPassFilter => "highPassFilter",
            AudioSettings => "audioSettings",
            GroupAudioDelay => "GroupAudioDelay",
            AudioOutput => "audioOutput",
            AudioInput => "audioInput",
            Subwoofer => "subwoofer",
            WirelessSub => "wirelessSub",
            AddSubwoofer => "addSubwoofer",
            SyncAudio => "syncAudio",
            SurroundAudio => "surround_audio",
            HeightAudio => "height_audio",
            AlexaSettings => "alexaSettings",
            ChromecastAudio => "chromecastAudio",
            Squeezelite => "squeezelite",
            HiPlay => "hiPlay",
            QPlay3 => "qPlay3",
            EnableTheater => "enableTheater",
            CenterSetup => "centerSetup",
            SurroundSetup => "surroundSetup",
            HeightSetup => "heightSetup",
            StereoPairSetup => "stereoPairSetup",
            MoreStreamingServices => "moreStreamingServices",
            Trigger => "trigger",
            StatusLight => "statusLight",
            KnobVolumeStep => "knobVolumeStep",
            PromptSound => "PromptSound",
            TouchControls => "touchControls",
            VolumeLight => "volumeLight",
            OverrideVolumeButtons => "overrideVolumeButtons",
            Reboot => "reboot",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    support_settings: Vec<SettingEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingEntry {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    support_product: Vec<String>,
    #[serde(default)]
    un_support_product: Vec<String>,
    #[serde(default)]
    group: String,
}

#[derive(Debug, Deserialize)]
struct DevicesFile {
    device_info: Vec<DeviceEntry>,
}

#[derive(Debug, Deserialize)]
struct DeviceEntry {
    #[serde(default)]
    project: Vec<String>,
    #[serde(default)]
    pid: Vec<String>,
    #[serde(default)]
    name: String,
}

static SETTINGS: LazyLock<SettingsFile> = LazyLock::new(|| {
    serde_json::from_str(SETTINGS_JSON).expect("bundled device_settings_config.json")
});
static DEVICES: LazyLock<DevicesFile> =
    LazyLock::new(|| serde_json::from_str(DEVICES_JSON).expect("bundled device_config_info.json"));

/// Static product facts from `device_config_info.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductInfo {
    pub name: String,
    pub pids: Vec<String>,
}

impl ProductInfo {
    pub fn for_project(project: &str) -> Option<Self> {
        DEVICES
            .device_info
            .iter()
            .find(|d| d.project.iter().any(|p| p == project))
            .map(|d| ProductInfo {
                name: d.name.clone(),
                pids: d.pid.clone(),
            })
    }
}

/// Capability view for one device.
#[derive(Debug, Clone)]
pub struct Capabilities {
    project: String,
    device_name: String,
}

impl Capabilities {
    pub fn new(project: impl Into<String>, device_name: impl Into<String>) -> Self {
        Self {
            project: project.into(),
            device_name: device_name.into(),
        }
    }

    fn matches(&self, list: &[String]) -> bool {
        list.iter().any(|p| {
            *p == self.project
                || (!self.device_name.is_empty() && *p == self.device_name)
                // entries such as "_Mini" act as suffix patterns in the app
                || (p.starts_with('_') && self.project.ends_with(p.as_str()))
        })
    }

    pub fn supports(&self, setting: SettingType) -> bool {
        let key = setting.key();
        let Some(entry) = SETTINGS.support_settings.iter().find(|e| e.kind == key) else {
            return false;
        };
        if !entry.support_product.is_empty() && !self.matches(&entry.support_product) {
            return false;
        }
        !self.matches(&entry.un_support_product)
    }

    /// Settings group (as named in the app) for a setting type.
    pub fn group_of(setting: SettingType) -> Option<&'static str> {
        SETTINGS
            .support_settings
            .iter()
            .find(|e| e.kind == setting.key())
            .map(|e| e.group.as_str())
    }

    /// Supported settings grouped as in the app, in the app's order:
    /// `(group key, settings)`.
    pub fn grouped(&self) -> Vec<(&'static str, Vec<SettingType>)> {
        let mut out: Vec<(&'static str, Vec<SettingType>)> = Vec::new();
        for e in &SETTINGS.support_settings {
            let Some(t) = SettingType::from_key(&e.kind) else {
                continue;
            };
            if !self.supports(t) {
                continue;
            }
            match out.iter_mut().find(|(g, _)| *g == e.group.as_str()) {
                Some((_, v)) => v.push(t),
                None => out.push((e.group.as_str(), vec![t])),
            }
        }
        out
    }

    /// Display name for a settings group key from the bundled table.
    pub fn group_label(group: &str) -> &str {
        match group {
            "Home_Theater" => "Home theater",
            "G_Subwoofer" => "Subwoofer",
            "Voice" => "Streaming & voice",
            other => other,
        }
    }

    pub fn product_name(&self) -> Option<String> {
        ProductInfo::for_project(&self.project).map(|p| p.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_type_exists_in_bundled_table() {
        use SettingType::*;
        for s in [
            Rename,
            DeviceInfo,
            Alarm,
            Preset,
            NetworkStatus,
            StandbyMode,
            Remote,
            ScreenSettings,
            Eq,
            RoomCorrection,
            DynamicBass,
            HighPassFilter,
            AudioSettings,
            GroupAudioDelay,
            AudioOutput,
            AudioInput,
            Subwoofer,
            WirelessSub,
            AddSubwoofer,
            SyncAudio,
            SurroundAudio,
            HeightAudio,
            AlexaSettings,
            ChromecastAudio,
            Squeezelite,
            HiPlay,
            QPlay3,
            EnableTheater,
            CenterSetup,
            SurroundSetup,
            HeightSetup,
            StereoPairSetup,
            MoreStreamingServices,
            Trigger,
            StatusLight,
            KnobVolumeStep,
            PromptSound,
            TouchControls,
            VolumeLight,
            OverrideVolumeButtons,
            Reboot,
        ] {
            assert!(
                Capabilities::group_of(s).is_some(),
                "{s:?} missing from table"
            );
        }
    }

    #[test]
    fn all_and_from_key_round_trip() {
        for s in SettingType::ALL {
            assert_eq!(SettingType::from_key(s.key()), Some(s));
        }
    }

    #[test]
    fn groups_follow_app_order() {
        let g = Capabilities::new("WiiM_Amp", "").grouped();
        assert_eq!(g[0].0, "Device");
        assert!(
            g.iter()
                .any(|(k, v)| *k == "Hardware" && v.contains(&SettingType::Reboot))
        );
    }

    #[test]
    fn audio_pro_a10_wiim_edition_gating() {
        let caps = Capabilities::new("AudioPro_A10MKII_WiiM", "");
        assert!(!caps.supports(SettingType::AudioOutput));
        assert!(!caps.supports(SettingType::Subwoofer));
        assert!(!caps.supports(SettingType::StatusLight));
        assert!(caps.supports(SettingType::Eq));
        assert!(!caps.supports(SettingType::ScreenSettings));
    }

    #[test]
    fn wiim_ultra_gating() {
        let caps = Capabilities::new("WiiM_Ultra", "");
        assert!(caps.supports(SettingType::ScreenSettings));
        assert!(caps.supports(SettingType::CenterSetup));
        assert!(caps.supports(SettingType::Subwoofer));
        assert!(!caps.supports(SettingType::HeightSetup));
        assert_eq!(caps.product_name().as_deref(), Some("WiiM Ultra"));
    }
}
