//! Typed commands for `httpapi.asp?command=`.

use std::borrow::Cow;

/// Repeat/shuffle modes accepted by `setPlayerCmd:loopmode:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    RepeatAll = 0,
    RepeatOne = 1,
    ShuffleRepeat = 2,
    Shuffle = 3,
    Sequential = 4,
    ShuffleRepeatOne = 5,
}

impl LoopMode {
    pub fn from_code(c: i64) -> Self {
        match c {
            0 => Self::RepeatAll,
            1 => Self::RepeatOne,
            2 => Self::ShuffleRepeat,
            3 => Self::Shuffle,
            5 => Self::ShuffleRepeatOne,
            _ => Self::Sequential,
        }
    }
    pub fn is_shuffle(self) -> bool {
        matches!(
            self,
            Self::ShuffleRepeat | Self::Shuffle | Self::ShuffleRepeatOne
        )
    }
    /// Toggle shuffle while keeping the repeat behaviour.
    pub fn toggled_shuffle(self) -> Self {
        match self {
            Self::RepeatAll => Self::ShuffleRepeat,
            Self::RepeatOne => Self::ShuffleRepeatOne,
            Self::Sequential => Self::Shuffle,
            Self::ShuffleRepeat => Self::RepeatAll,
            Self::ShuffleRepeatOne => Self::RepeatOne,
            Self::Shuffle => Self::Sequential,
        }
    }
    /// Cycle repeat: off -> all -> one -> off, keeping shuffle.
    pub fn cycled_repeat(self) -> Self {
        match self {
            Self::Sequential => Self::RepeatAll,
            Self::RepeatAll => Self::RepeatOne,
            Self::RepeatOne => Self::Sequential,
            Self::Shuffle => Self::ShuffleRepeat,
            Self::ShuffleRepeat => Self::ShuffleRepeatOne,
            Self::ShuffleRepeatOne => Self::Shuffle,
        }
    }
}

/// Input / source selection (`setPlayerCmd:switchmode:<token>`), and decoding of the
/// `mode` field of `getPlayerStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaySource {
    Network,
    Bluetooth,
    LineIn,
    LineIn2,
    Optical,
    Coaxial,
    Hdmi,
    Usb,
    Phono,
    AirPlay,
    Dlna,
    Spotify,
    TidalConnect,
    Slave,
    Idle,
    Other(i64),
}

impl PlaySource {
    /// Inputs a user can switch to explicitly.
    pub const SWITCHABLE: [PlaySource; 9] = [
        Self::Network,
        Self::Bluetooth,
        Self::LineIn,
        Self::LineIn2,
        Self::Optical,
        Self::Coaxial,
        Self::Hdmi,
        Self::Usb,
        Self::Phono,
    ];

    pub fn switch_token(self) -> Option<&'static str> {
        Some(match self {
            Self::Network => "wifi",
            Self::Bluetooth => "bluetooth",
            Self::LineIn => "line-in",
            Self::LineIn2 => "line-in2",
            Self::Optical => "optical",
            Self::Coaxial => "co-axial",
            Self::Hdmi => "HDMI",
            Self::Usb => "udisk",
            Self::Phono => "phono",
            _ => return None,
        })
    }

    pub fn from_mode(mode: i64) -> Self {
        match mode {
            -1 | 0 => Self::Idle,
            1 => Self::AirPlay,
            2 => Self::Dlna,
            10..=20 => Self::Network,
            31 => Self::Spotify,
            32 => Self::TidalConnect,
            40 => Self::LineIn,
            41 => Self::Bluetooth,
            43 => Self::Optical,
            44 => Self::Coaxial,
            47 => Self::LineIn2,
            49 => Self::Hdmi,
            51 => Self::Usb,
            54 => Self::Phono,
            99 => Self::Slave,
            other => Self::Other(other),
        }
    }

    /// Map an input `mode` token from `getAudioInputCapbility` to a switchable source.
    pub fn from_input_mode(mode: &str) -> Option<Self> {
        Some(match mode.to_ascii_lowercase().as_str() {
            "wifi" | "network" => Self::Network,
            "bluetooth" | "bt" => Self::Bluetooth,
            "line-in" | "linein" | "auxin" | "aux" => Self::LineIn,
            "line-in2" | "linein2" => Self::LineIn2,
            "optical" | "spdif" => Self::Optical,
            "co-axial" | "coaxial" | "coax" => Self::Coaxial,
            "hdmi" | "arc" => Self::Hdmi,
            "udisk" | "usb" => Self::Usb,
            "phono" => Self::Phono,
            _ => return None,
        })
    }

    pub fn label(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::Network => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::LineIn => "Line in",
            Self::LineIn2 => "Line in 2",
            Self::Optical => "Optical",
            Self::Coaxial => "Coaxial",
            Self::Hdmi => "HDMI ARC",
            Self::Usb => "USB",
            Self::Phono => "Phono",
            Self::AirPlay => "AirPlay",
            Self::Dlna => "DLNA",
            Self::Spotify => "Spotify Connect",
            Self::TidalConnect => "TIDAL Connect",
            Self::Slave => "Grouped",
            Self::Idle => "Idle",
            Self::Other(n) => return Cow::Owned(format!("Mode {n}")),
        })
    }
}

/// A command for the HTTP API. [`Command::Raw`] passes anything else through verbatim.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    GetStatusEx,
    GetPlayerStatus,
    GetMetaInfo,
    GetPresetInfo,
    Pause,
    Resume,
    TogglePlay,
    Stop,
    Next,
    Previous,
    /// Seek to an absolute position in seconds.
    Seek(u32),
    /// Volume 0..=100.
    Volume(u8),
    Mute(bool),
    Loop(LoopMode),
    Switch(PlaySource),
    /// Trigger preset 1..=12.
    PlayPreset(u8),
    /// Play a URL directly.
    PlayUrl(String),
    SetDeviceName(String),
    /// Sleep timer in seconds; `0` cancels.
    SetShutdown(u32),
    GetShutdown,
    Reboot,
    // ---- multiroom (run on the device noted) ----
    /// Slave: join the group led by the master at this IP (router/LAN mode).
    JoinGroup(std::net::IpAddr),
    /// Slave: leave its group.
    LeaveGroup,
    /// Master: dissolve the whole group.
    Ungroup,
    /// Master: list group members.
    GetSlaveList,
    /// Master: remove a member.
    SlaveKickout(std::net::IpAddr),
    /// Master: set a member's volume 0..=100.
    SlaveVolume(std::net::IpAddr, u8),
    /// Master: mute/unmute a member.
    SlaveMute(std::net::IpAddr, bool),
    /// Master: set a member's output channel.
    SlaveChannel(std::net::IpAddr, Channel),
    /// Master: set the volume of every member at once.
    GroupVolume(u8),
    /// Saved ("persistent") groups stored on the master.
    GetNameGroupList,
    /// Activate a saved group by id.
    SetCurrentNameGroup(String),
    /// Extra playback delay of this device within a group.
    GetSyncPlayExtraDelay,
    /// Global multiroom lead time in ms.
    GetLeadTime,
    // ---- device settings ----
    RestoreToDefault,
    /// Volume ceiling 0..=100.
    SetMaxVolume(u8),
    /// Volume change per click for a physical control.
    SetVolumeStep(crate::settings::VolumeStepKind, u8),
    GetVolumeStep(crate::settings::VolumeStepKind),
    /// Disable low-priority voice prompts (e.g. connection sounds).
    SetLowPriorityPromptDisabled(bool),
    GetLowPriorityPromptDisabled,
    GetAudioInputCapability,
    GetAudioInputEnable,
    GetAudioOutputCapability,
    GetActiveOutput,
    GetSoundCardModes,
    GetPowerModeTime,
    /// Standby after this many idle seconds; -1 never (the app's "Standby" picker).
    SetStandbyAfter(i64),
    /// Select a sound-card output; the body comes from [`crate::settings::SoundCardMode::switch_body`].
    SetSoundCardOutput(String),
    /// Scan for Bluetooth devices for N seconds (the app uses 3).
    BtStartScan(u8),
    BtScanResult,
    BtHistory,
    BtStatus,
    /// Connect to a Bluetooth headphone or speaker (its address) and play through it.
    BtConnectSink(String),
    BtDisconnectSink(String),
    /// Forget a paired device.
    BtForget(String),
    /// Switch the 12V trigger output on or off once (the app's "Trigger on once").
    SetTriggerOut(bool),
    /// Status light on or off.
    SetStatusLight(bool),
    GetStatusLight,
    /// Volume indicator light on or off.
    SetVolumeLight(bool),
    GetVolumeLight,
    /// Alarm slot 0..=2.
    GetAlarmClock(u8),
    // ---- EQ ----
    Eq(crate::eq::EqCommand),
    /// Left/right balance, -1.0 (left) to 1.0 (right).
    SetBalance(f32),
    GetBalance,
    Raw(String),
}

/// Output channel of a speaker within a group / stereo pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Stereo = 0,
    Left = 1,
    Right = 2,
}

impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Stereo, Channel::Left, Channel::Right];

    pub fn from_code(c: i64) -> Self {
        match c {
            1 => Self::Left,
            2 => Self::Right,
            _ => Self::Stereo,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo => "Stereo",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

impl std::fmt::Display for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl Command {
    pub fn to_command_string(&self) -> Cow<'_, str> {
        use Command::*;
        Cow::Owned(match self {
            GetStatusEx => "getStatusEx".into(),
            GetPlayerStatus => "getPlayerStatus".into(),
            GetMetaInfo => "getMetaInfo".into(),
            GetPresetInfo => "getPresetInfo".into(),
            Pause => "setPlayerCmd:pause".into(),
            Resume => "setPlayerCmd:resume".into(),
            TogglePlay => "setPlayerCmd:onepause".into(),
            Stop => "setPlayerCmd:stop".into(),
            Next => "setPlayerCmd:next".into(),
            Previous => "setPlayerCmd:prev".into(),
            Seek(s) => format!("setPlayerCmd:seek:{s}"),
            Volume(v) => format!("setPlayerCmd:vol:{}", (*v).min(100)),
            Mute(m) => format!("setPlayerCmd:mute:{}", *m as u8),
            Loop(l) => format!("setPlayerCmd:loopmode:{}", *l as u8),
            Switch(src) => format!(
                "setPlayerCmd:switchmode:{}",
                src.switch_token().unwrap_or("wifi")
            ),
            PlayPreset(n) => format!("MCUKeyShortClick:{}", (*n).clamp(1, 12)),
            PlayUrl(u) => format!("setPlayerCmd:play:{u}"),
            SetDeviceName(n) => format!("setDeviceName:{n}"),
            SetShutdown(s) => format!("setShutdown:{s}"),
            GetShutdown => "getShutdown".into(),
            Reboot => "reboot".into(),
            JoinGroup(ip) => format!("ConnectMasterAp:JoinGroupMaster:eth{ip}:wifi0.0.0.0"),
            LeaveGroup => "multiroom:LeaveGroup".into(),
            Ungroup => "multiroom:Ungroup".into(),
            GetSlaveList => "multiroom:getSlaveList".into(),
            SlaveKickout(ip) => format!("multiroom:SlaveKickout:{ip}"),
            SlaveVolume(ip, v) => format!("multiroom:SlaveVolume:{ip}:{}", (*v).min(100)),
            SlaveMute(ip, m) => format!("multiroom:SlaveMute:{ip}:{}", *m as u8),
            SlaveChannel(ip, c) => format!("multiroom:SlaveChannel:{ip}:{}", *c as u8),
            GroupVolume(v) => format!("setPlayerCmd:slave_vol:{}", (*v).min(100)),
            GetNameGroupList => "multiroom:getnamegrouplist".into(),
            SetCurrentNameGroup(id) => format!("multiroom:setcurrentnamegroup:{id}"),
            GetSyncPlayExtraDelay => "GetSyncPlayExtraDelay".into(),
            GetLeadTime => "multiroom:ConfigGet:leadtime".into(),
            RestoreToDefault => "restoreToDefault".into(),
            SetMaxVolume(v) => format!("setMaxVolume:{}", (*v).min(100)),
            SetVolumeStep(k, n) => format!("set_{}_volume_step:{}", k.key(), (*n).max(1)),
            GetVolumeStep(k) => format!("get_{}_volume_step", k.key()),
            SetLowPriorityPromptDisabled(d) => format!("disableLowPriorityPrompt:{}", *d as u8),
            GetLowPriorityPromptDisabled => "getLowPriorityPromptDisable".into(),
            GetAudioInputCapability => "getAudioInputCapbility".into(),
            GetAudioInputEnable => "getAudioInputEnable".into(),
            GetAudioOutputCapability => "getAudioOutputCapbility".into(),
            GetActiveOutput => "getActiveSoundCardOutputMode".into(),
            GetSoundCardModes => "getSoundCardModeSupportList".into(),
            GetPowerModeTime => "getPowerModeTime".into(),
            // The app writes the space before the closing brace too.
            SetStandbyAfter(s) => format!(r#"setPowerModeTime:{{"idleInterval":"{s}" }}"#),
            SetSoundCardOutput(body) => format!("setSoundCardOutputMode:{body}"),
            BtStartScan(s) => format!("startbtdiscovery:{s}"),
            BtScanResult => "getbtdiscoveryresult".into(),
            BtHistory => "getbthistory".into(),
            BtStatus => "getbtstatus".into(),
            BtConnectSink(a) => format!("connectbta2dpsynk:{a}"),
            BtDisconnectSink(a) => format!("disconnectbta2dpsynk:{a}"),
            BtForget(a) => format!("delbthistory:{a}"),
            SetTriggerOut(on) => format!("setTriggeroutStatus:{}", *on as u8),
            SetStatusLight(on) => format!("LED_SWITCH_SET:{}", *on as u8),
            GetStatusLight => "LED_SWITCH_GET".into(),
            SetVolumeLight(on) => format!("VOL_LED_SWITCH_SET:{}", *on as u8),
            GetVolumeLight => "VOL_LED_SWITCH_GET".into(),
            GetAlarmClock(n) => format!("getAlarmClock:{}", (*n).min(2)),
            Eq(e) => e.to_command_string(),
            SetBalance(b) => {
                let b = (b.clamp(-1.0, 1.0) * 100.0).round() / 100.0;
                format!("setChannelBalance:{b}")
            }
            GetBalance => "getChannelBalance".into(),
            Raw(r) => return Cow::Borrowed(r.as_str()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_commands() {
        assert_eq!(
            Command::Volume(150).to_command_string(),
            "setPlayerCmd:vol:100"
        );
        assert_eq!(
            Command::Switch(PlaySource::Hdmi).to_command_string(),
            "setPlayerCmd:switchmode:HDMI"
        );
        assert_eq!(
            Command::PlayPreset(0).to_command_string(),
            "MCUKeyShortClick:1"
        );
        assert_eq!(
            Command::Loop(LoopMode::Shuffle).to_command_string(),
            "setPlayerCmd:loopmode:3"
        );
        assert_eq!(
            Command::Raw("EQGetList".into()).to_command_string(),
            "EQGetList"
        );
    }

    #[test]
    fn encodes_hardware_settings_like_the_app() {
        assert_eq!(
            Command::SetStandbyAfter(120).to_command_string(),
            r#"setPowerModeTime:{"idleInterval":"120" }"#
        );
        assert_eq!(
            Command::SetStandbyAfter(-1).to_command_string(),
            r#"setPowerModeTime:{"idleInterval":"-1" }"#
        );
        assert_eq!(
            Command::SetStatusLight(false).to_command_string(),
            "LED_SWITCH_SET:0"
        );
        assert_eq!(
            Command::SetTriggerOut(true).to_command_string(),
            "setTriggeroutStatus:1"
        );
        assert_eq!(
            Command::SetVolumeLight(true).to_command_string(),
            "VOL_LED_SWITCH_SET:1"
        );
    }

    #[test]
    fn encodes_multiroom_commands() {
        let ip: std::net::IpAddr = "192.168.1.10".parse().unwrap();
        assert_eq!(
            Command::JoinGroup(ip).to_command_string(),
            "ConnectMasterAp:JoinGroupMaster:eth192.168.1.10:wifi0.0.0.0"
        );
        assert_eq!(
            Command::SlaveVolume(ip, 120).to_command_string(),
            "multiroom:SlaveVolume:192.168.1.10:100"
        );
        assert_eq!(
            Command::SlaveChannel(ip, Channel::Right).to_command_string(),
            "multiroom:SlaveChannel:192.168.1.10:2"
        );
        assert_eq!(
            Command::GroupVolume(30).to_command_string(),
            "setPlayerCmd:slave_vol:30"
        );
        use crate::settings::VolumeStepKind;
        assert_eq!(
            Command::SetVolumeStep(VolumeStepKind::Cec, 0).to_command_string(),
            "set_cec_volume_step:1"
        );
        assert_eq!(
            Command::GetVolumeStep(VolumeStepKind::Button).to_command_string(),
            "get_button_volume_step"
        );
    }

    #[test]
    fn loop_mode_toggles_round_trip() {
        for c in 0..=5 {
            let m = LoopMode::from_code(c);
            assert_eq!(m.toggled_shuffle().toggled_shuffle(), m);
            assert_eq!(m.cycled_repeat().cycled_repeat().cycled_repeat(), m);
        }
    }
}
