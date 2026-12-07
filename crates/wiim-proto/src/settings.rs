//! Device-settings responses. Shapes captured from a WiiM Amp and an Audio Pro A10 MkII
//! WiiM Edition (firmware 5.2).

use crate::PlaySource;
use crate::lenient;
use serde::{Deserialize, Serialize};

/// `getAudioInputCapbility` / `getAudioInputEnable` (firmware spelling).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AudioInputs {
    #[serde(rename = "audioInput")]
    pub inputs: Vec<AudioInput>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AudioInput {
    #[serde(deserialize_with = "lenient::string")]
    pub mode: String,
    /// Only present in `getAudioInputEnable`.
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub enable: Option<i64>,
}

impl AudioInput {
    pub fn source(&self) -> Option<PlaySource> {
        PlaySource::from_input_mode(&self.mode)
    }
    pub fn enabled(&self) -> bool {
        self.enable != Some(0)
    }
}

impl AudioInputs {
    /// Switchable sources, in device order, deduplicated.
    pub fn sources(&self) -> Vec<PlaySource> {
        let mut out = Vec::new();
        for s in self
            .inputs
            .iter()
            .filter(|i| i.enabled())
            .filter_map(AudioInput::source)
        {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }
}

/// `getAudioOutputCapbility`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AudioOutputs {
    #[serde(rename = "audioOutput")]
    pub outputs: Vec<AudioOutputMode>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AudioOutputMode {
    #[serde(deserialize_with = "lenient::string")]
    pub mode: String,
}

/// Human label for an `AUDIO_OUTPUT_*_MODE` token.
pub fn output_mode_label(mode: &str) -> String {
    let core = mode
        .trim_start_matches("AUDIO_OUTPUT_")
        .trim_end_matches("_MODE");
    match core {
        "SPEAKER" => "Speaker / line out".into(),
        "UAC_CARD" => "USB DAC".into(),
        "BT_SOURCE" => "Bluetooth".into(),
        "DLNA_CAST" => "Audio Cast".into(),
        "AIRPLAY_CAST" => "AirPlay Cast".into(),
        "SPDIF" => "Optical".into(),
        "COAX" => "Coaxial".into(),
        "AUX" => "Line out".into(),
        "HEADPHONE" => "Headphones".into(),
        "HDMI" => "HDMI".into(),
        other => other.replace('_', " ").to_lowercase(),
    }
}

/// `getActiveSoundCardOutputMode`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ActiveOutput {
    #[serde(deserialize_with = "lenient::string")]
    pub mode: String,
    #[serde(rename = "devName", deserialize_with = "lenient::string")]
    pub dev_name: String,
    #[serde(rename = "btSource", deserialize_with = "lenient::opt_i64")]
    pub bt_source: Option<i64>,
    #[serde(rename = "audioCast", deserialize_with = "lenient::opt_i64")]
    pub audio_cast: Option<i64>,
}

/// One entry of `getSoundCardModeSupportList`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct SoundCardMode {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub index: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub mode: String,
    #[serde(rename = "soundCard")]
    pub card: SoundCard,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct SoundCard {
    #[serde(rename = "devName", deserialize_with = "lenient::string")]
    pub dev_name: String,
    #[serde(rename = "cardId", deserialize_with = "lenient::string")]
    pub card_id: String,
    #[serde(rename = "bitDepthSupportList")]
    pub bit_depths: Vec<u32>,
    #[serde(rename = "sampleRateSupportList")]
    pub sample_rates: Vec<u32>,
    #[serde(rename = "supportDigitalFilter", deserialize_with = "lenient::opt_i64")]
    pub digital_filter: Option<i64>,
}

impl SoundCardMode {
    /// The body of `setSoundCardOutputMode:` that selects this output, as the app builds it
    /// (`AudioOutputSoundCardMode.toBody`): index, mode, cardId, devName and devNameHex (the
    /// name's UTF-8 bytes in upper-case hex), in that order.
    pub fn switch_body(&self) -> String {
        let s = |v: &str| serde_json::Value::String(v.to_string()).to_string();
        let hex: String = self
            .card
            .dev_name
            .bytes()
            .map(|b| format!("{b:02X}"))
            .collect();
        format!(
            r#"{{"index":{},"mode":{},"cardId":{},"devName":{},"devNameHex":{}}}"#,
            self.index.unwrap_or(0),
            s(&self.mode),
            s(&self.card.card_id),
            s(&self.card.dev_name),
            s(&hex),
        )
    }
}

impl SoundCard {
    /// e.g. `up to 32-bit / 192 kHz`.
    pub fn summary(&self) -> String {
        match (self.bit_depths.iter().max(), self.sample_rates.iter().max()) {
            (Some(b), Some(r)) => format!("up to {b}-bit / {} kHz", *r as f32 / 1000.0),
            _ => String::new(),
        }
    }
}

/// `getPowerModeTime`: power-state timers in seconds.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct PowerModeTime {
    #[serde(rename = "idleInterval", deserialize_with = "lenient::opt_i64")]
    pub idle: Option<i64>,
    #[serde(rename = "standbyInterval", deserialize_with = "lenient::opt_i64")]
    pub standby: Option<i64>,
    #[serde(rename = "sleepInterval", deserialize_with = "lenient::opt_i64")]
    pub sleep: Option<i64>,
    #[serde(rename = "poweroffInterval", deserialize_with = "lenient::opt_i64")]
    pub poweroff: Option<i64>,
}

/// `getAlarmClock:N`. Disabled slots only carry `enable`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct AlarmSlot {
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub enable: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub trigger: Option<i64>,
    #[serde(deserialize_with = "lenient::opt_i64")]
    pub operation: Option<i64>,
    #[serde(deserialize_with = "lenient::string")]
    pub date: String,
    #[serde(deserialize_with = "lenient::string")]
    pub time: String,
    #[serde(deserialize_with = "lenient::string")]
    pub path: String,
}

impl AlarmSlot {
    pub fn enabled(&self) -> bool {
        self.enable == Some(1)
    }
}

/// Which physical control a volume step applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VolumeStepKind {
    Button,
    Remote,
    Cec,
}

impl VolumeStepKind {
    pub const ALL: [VolumeStepKind; 3] = [Self::Button, Self::Remote, Self::Cec];

    pub fn key(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Remote => "remote",
            Self::Cec => "cec",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Button => "Knob / buttons",
            Self::Remote => "Remote control",
            Self::Cec => "TV remote (HDMI CEC)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inputs_and_maps_sources() {
        let amp: AudioInputs = serde_json::from_str(
            r#"{ "ver": "1.0", "audioInput": [ { "mode": "wifi" }, { "mode": "line-in" },
               { "mode": "bluetooth" }, { "mode": "optical" }, { "mode": "HDMI" }, { "mode": "udisk" } ] }"#,
        )
        .unwrap();
        assert_eq!(
            amp.sources(),
            vec![
                PlaySource::Network,
                PlaySource::LineIn,
                PlaySource::Bluetooth,
                PlaySource::Optical,
                PlaySource::Hdmi,
                PlaySource::Usb
            ]
        );
        let a10: AudioInputs = serde_json::from_str(
            r#"{ "ver": "1.0", "audioInput": [ { "mode": "wifi", "enable": 1 }, { "mode": "auxIn", "enable": 1 },
               { "mode": "bluetooth", "enable": 0 } ] }"#,
        )
        .unwrap();
        assert_eq!(a10.sources(), vec![PlaySource::Network, PlaySource::LineIn]);
    }

    #[test]
    fn parses_outputs_and_sound_cards() {
        let o: AudioOutputs = serde_json::from_str(
            r#"{ "ver": "1.0", "audioOutput": [ { "mode": "AUDIO_OUTPUT_SPEAKER_MODE" }, { "mode": "AUDIO_OUTPUT_UAC_CARD_MODE" } ] }"#,
        )
        .unwrap();
        assert_eq!(output_mode_label(&o.outputs[1].mode), "USB DAC");
        let a: ActiveOutput = serde_json::from_str(
            r#"{"index":"1","mode":"AUDIO_OUTPUT_SPEAKER_MODE","cardId":"hw:0,1","devName":"Speaker Out","btSource":"0","audioCast":"0"}"#,
        )
        .unwrap();
        assert_eq!(a.dev_name, "Speaker Out");
        let cards: Vec<SoundCardMode> = serde_json::from_str(
            r#"[ { "index": 1, "mode": "AUDIO_OUTPUT_SPEAKER_MODE", "soundCard": { "cardName": "X", "devName": "Speaker Out",
               "cardId": "hw:0,1", "bitDepthSupportList": [ 16, 24, 32 ],
               "sampleRateSupportList": [ 44100, 48000, 96000, 192000 ], "supportDigitalFilter": 1 } } ]"#,
        )
        .unwrap();
        assert_eq!(cards[0].card.summary(), "up to 32-bit / 192 kHz");
        assert_eq!(
            cards[0].switch_body(),
            r#"{"index":1,"mode":"AUDIO_OUTPUT_SPEAKER_MODE","cardId":"hw:0,1","devName":"Speaker Out","devNameHex":"537065616B6572204F7574"}"#
        );
    }

    #[test]
    fn parses_power_and_alarms() {
        let p: PowerModeTime = serde_json::from_str(
            r#"{"idleInterval":"120","standbyInterval":"3600","sleepInterval":"60","poweroffInterval":"0","semiactiveInterval":"15"}"#,
        )
        .unwrap();
        assert_eq!(p.standby, Some(3600));
        let a: AlarmSlot = serde_json::from_str(r#"{"enable":"0"}"#).unwrap();
        assert!(!a.enabled());
    }
}
