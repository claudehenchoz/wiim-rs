//! Per-source equaliser (firmware "EQ v2"), verified on a WiiM Amp and an Audio Pro A10 MkII
//! WiiM Edition running firmware 5.2.
//!
//! The DSP runs MOD Devices LV2 plugins. Every input ("source") has its own state for each
//! plugin, plus which plugin is active and whether EQ is on:
//!
//! * [`EqPlugin::Graphic`]: `caps/Eq10HP`, 10 octave bands (31 Hz to 16 kHz), gain in dB.
//! * [`EqPlugin::Parametric`]: `caps/EqNp`, 12 bands `a`..`l`, each with `mode`, `freq`, `q`
//!   (classic Q) and `gain` (dB).
//!
//! The firmware stores parameter values as given, without clamping, so callers must enforce
//! ranges ([`GAIN_RANGE`], [`FREQ_RANGE`], [`Q_RANGE`]).

use crate::lenient;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const GAIN_RANGE: (f64, f64) = (-12.0, 12.0);
/// The WiiM Home app's PEQ editor limits (gain step 0.1 dB, Q step 0.1, frequency step 1 Hz).
pub const FREQ_RANGE: (f64, f64) = (10.0, 22_000.0);
pub const Q_RANGE: (f64, f64) = (0.1, 24.0);
/// Parametric bands, named `a`..`l` in parameter names.
pub const PEQ_BANDS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EqPlugin {
    Graphic,
    Parametric,
}

impl EqPlugin {
    pub const ALL: [EqPlugin; 2] = [Self::Graphic, Self::Parametric];

    pub fn uri(self) -> &'static str {
        match self {
            Self::Graphic => "http://moddevices.com/plugins/caps/Eq10HP",
            Self::Parametric => "http://moddevices.com/plugins/caps/EqNp",
        }
    }

    pub fn from_uri(uri: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.uri() == uri)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Graphic => "graphic",
            Self::Parametric => "parametric",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Graphic => "Graphic EQ",
            Self::Parametric => "Parametric EQ",
        }
    }
}

impl std::fmt::Display for EqPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// One plugin parameter as the firmware reports it.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct EqParam {
    pub param_name: String,
    pub value: f64,
}

/// `EQGetLV2SourceBandEx` / `EQv2SourceLoad` response.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct EqState {
    #[serde(deserialize_with = "lenient::string")]
    pub source_name: String,
    #[serde(rename = "EQStat", deserialize_with = "lenient::string")]
    pub stat: String,
    #[serde(rename = "Name", deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(rename = "pluginURI", deserialize_with = "lenient::string")]
    pub plugin_uri: String,
    #[serde(rename = "channelMode", deserialize_with = "lenient::string")]
    pub channel_mode: String,
    #[serde(rename = "EQBand")]
    pub bands: Vec<EqParam>,
}

impl EqState {
    /// Whether EQ is on for this source *with this plugin*.
    pub fn is_on(&self) -> bool {
        self.stat.eq_ignore_ascii_case("on")
    }

    pub fn plugin(&self) -> Option<EqPlugin> {
        EqPlugin::from_uri(&self.plugin_uri)
    }

    pub fn param(&self, name: &str) -> Option<f64> {
        self.bands
            .iter()
            .find(|p| p.param_name.eq_ignore_ascii_case(name))
            .map(|p| p.value)
    }

    /// Graphic bands as `(param name, gain dB)`.
    pub fn graphic_bands(&self) -> Vec<(String, f64)> {
        self.bands
            .iter()
            .map(|p| (p.param_name.clone(), p.value))
            .collect()
    }

    /// Parametric bands `a`..`l`; missing parameters get defaults.
    pub fn parametric_bands(&self) -> Vec<PeqBand> {
        (0..PEQ_BANDS)
            .map(|i| {
                let c = band_letter(i);
                let get = |k: &str| self.param(&format!("{c}_{k}"));
                PeqBand {
                    mode: PeqMode::from_value(get("mode").unwrap_or(1.0)),
                    freq: get("freq").unwrap_or(1000.0),
                    q: get("q").unwrap_or(0.71),
                    gain: get("gain").unwrap_or(0.0),
                }
            })
            .collect()
    }
}

fn band_letter(i: usize) -> char {
    (b'a' + i as u8) as char
}

/// Short axis label for a graphic band parameter (`band1khz` → `1k`).
pub fn graphic_band_label(param: &str) -> String {
    let p = param.to_ascii_lowercase();
    p.trim_start_matches("band")
        .trim_end_matches("hz")
        .to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeqMode {
    Off,
    LowShelf,
    Peak,
    HighShelf,
    /// 12 dB/oct low-pass; gain is ignored.
    LowPass,
    /// 12 dB/oct high-pass; gain is ignored.
    HighPass,
}

impl PeqMode {
    pub const ALL: [PeqMode; 6] = [
        Self::Peak,
        Self::LowShelf,
        Self::HighShelf,
        Self::LowPass,
        Self::HighPass,
        Self::Off,
    ];

    /// Firmware `mode` values as mapped by the WiiM Home app: -1 OFF, 0 LS, 1 PK, 2 HS,
    /// 3 LP, 5 HP (there is no 4).
    pub fn from_value(v: f64) -> Self {
        match v.round() as i64 {
            0 => Self::LowShelf,
            1 => Self::Peak,
            2 => Self::HighShelf,
            3 => Self::LowPass,
            5 => Self::HighPass,
            _ => Self::Off,
        }
    }

    /// Whether the filter has a gain parameter (shelves and peaks).
    pub fn has_gain(self) -> bool {
        matches!(self, Self::LowShelf | Self::Peak | Self::HighShelf)
    }

    pub fn value(self) -> f64 {
        match self {
            Self::Off => -1.0,
            Self::LowShelf => 0.0,
            Self::Peak => 1.0,
            Self::HighShelf => 2.0,
            Self::LowPass => 3.0,
            Self::HighPass => 5.0,
        }
    }
}

impl std::fmt::Display for PeqMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Off => "Off",
            Self::LowShelf => "Low shelf",
            Self::Peak => "Peak",
            Self::HighShelf => "High shelf",
            Self::LowPass => "Low-pass",
            Self::HighPass => "High-pass",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeqBand {
    pub mode: PeqMode,
    pub freq: f64,
    pub q: f64,
    pub gain: f64,
}

impl Default for PeqBand {
    fn default() -> Self {
        Self {
            mode: PeqMode::Off,
            freq: 1000.0,
            q: 0.71,
            gain: 0.0,
        }
    }
}

impl PeqBand {
    pub fn clamped(self) -> Self {
        Self {
            mode: self.mode,
            freq: self.freq.clamp(FREQ_RANGE.0, FREQ_RANGE.1),
            q: self.q.clamp(Q_RANGE.0, Q_RANGE.1),
            gain: self.gain.clamp(GAIN_RANGE.0, GAIN_RANGE.1),
        }
    }

    /// Parameters for band `index` (0 = `a`).
    pub fn params(&self, index: usize) -> Vec<EqParam> {
        let c = band_letter(index);
        let b = self.clamped();
        [
            ("mode", b.mode.value()),
            ("freq", b.freq),
            ("q", b.q),
            ("gain", b.gain),
        ]
        .into_iter()
        .map(|(k, v)| EqParam {
            param_name: format!("{c}_{k}"),
            value: v,
        })
        .collect()
    }

    /// Magnitude response in dB at `f` Hz (RBJ audio-EQ cookbook biquads at 48 kHz).
    pub fn response_db(&self, f: f64) -> f64 {
        if self.mode == PeqMode::Off || (self.mode.has_gain() && self.gain == 0.0) {
            return 0.0;
        }
        let fs = 48_000.0;
        let a = 10f64.powf(self.gain / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * self.freq.min(fs * 0.49) / fs;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * self.q.max(0.01));
        let sa = 2.0 * a.sqrt() * alpha;
        let (b0, b1, b2, a0, a1, a2) = match self.mode {
            PeqMode::Peak => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            PeqMode::LowShelf => (
                a * ((a + 1.0) - (a - 1.0) * cos + sa),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - sa),
                (a + 1.0) + (a - 1.0) * cos + sa,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - sa,
            ),
            PeqMode::HighShelf => (
                a * ((a + 1.0) + (a - 1.0) * cos + sa),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - sa),
                (a + 1.0) - (a - 1.0) * cos + sa,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - sa,
            ),
            PeqMode::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            PeqMode::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            PeqMode::Off => unreachable!(),
        };
        let w = 2.0 * std::f64::consts::PI * f / fs;
        let mag2 = |c0: f64, c1: f64, c2: f64| {
            let re = c0 + c1 * w.cos() + c2 * (2.0 * w).cos();
            let im = -(c1 * w.sin() + c2 * (2.0 * w).sin());
            re * re + im * im
        };
        10.0 * (mag2(b0, b1, b2) / mag2(a0, a1, a2)).log10()
    }
}

/// Summed response of all bands in dB at `f` Hz.
pub fn total_response_db(bands: &[PeqBand], f: f64) -> f64 {
    bands.iter().map(|b| b.response_db(f)).sum()
}

/// `EQv2GetNewList` response: built-in and user presets for one plugin.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct EqPresetList {
    pub preset: Vec<EqPresetEntry>,
    pub custom: Vec<EqPresetEntry>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct EqPresetEntry {
    #[serde(rename = "Name", deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(rename = "channelMode", deserialize_with = "lenient::string")]
    pub channel_mode: String,
}

/// EQ commands. Arguments are JSON bodies; names are escaped by `serde_json`.
#[derive(Debug, Clone, PartialEq)]
pub enum EqCommand {
    Get {
        source: String,
        plugin: EqPlugin,
    },
    /// Write parameters. Turns EQ on for the source with this plugin.
    SetParams {
        source: String,
        plugin: EqPlugin,
        params: Vec<EqParam>,
    },
    /// Turn EQ on for the source, making `plugin` the active one.
    On {
        source: String,
        plugin: EqPlugin,
    },
    Off {
        source: String,
        plugin: EqPlugin,
    },
    /// Apply a preset (built-in or custom). Turns EQ on.
    Load {
        source: String,
        plugin: EqPlugin,
        name: String,
    },
    /// Save the source's current curve as a custom preset.
    Save {
        source: String,
        plugin: EqPlugin,
        name: String,
    },
    Rename {
        plugin: EqPlugin,
        from: String,
        to: String,
    },
    Delete {
        plugin: EqPlugin,
        name: String,
    },
    Presets {
        plugin: EqPlugin,
    },
}

impl EqCommand {
    pub fn to_command_string(&self) -> String {
        use EqCommand::*;
        let (cmd, body) = match self {
            Get { source, plugin } => (
                "EQGetLV2SourceBandEx",
                json!({"source_name": source, "pluginURI": plugin.uri()}),
            ),
            SetParams {
                source,
                plugin,
                params,
            } => (
                "EQSetLV2SourceBand",
                json!({"pluginURI": plugin.uri(), "source_name": source, "EQBand": params, "channelMode": "Stereo"}),
            ),
            On { source, plugin } => (
                "EQChangeSourceFX",
                json!({"source_name": source, "pluginURI": plugin.uri()}),
            ),
            Off { source, plugin } => (
                "EQSourceOff",
                json!({"source_name": source, "pluginURI": plugin.uri()}),
            ),
            Load {
                source,
                plugin,
                name,
            } => (
                "EQv2SourceLoad",
                json!({"source_name": source, "pluginURI": plugin.uri(), "Name": name}),
            ),
            Save {
                source,
                plugin,
                name,
            } => (
                "EQSourceSave",
                json!({"source_name": source, "pluginURI": plugin.uri(), "Name": name}),
            ),
            Rename { plugin, from, to } => (
                "EQv2Rename",
                json!({"pluginURI": plugin.uri(), "Name": from, "newName": to}),
            ),
            Delete { plugin, name } => (
                "EQv2Delete",
                json!({"pluginURI": plugin.uri(), "Name": name}),
            ),
            Presets { plugin } => ("EQv2GetNewList", json!({"pluginURI": plugin.uri()})),
        };
        format!("{cmd}:{body}")
    }
}

/// Portable EQ curve for import/export.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct EqExport {
    /// Always `wiim-rs-eq`.
    pub format: String,
    pub version: u32,
    /// `graphic` or `parametric`.
    pub plugin: String,
    #[serde(default)]
    pub name: String,
    pub params: Vec<EqParam>,
}

impl EqExport {
    pub fn from_state(state: &EqState, plugin: EqPlugin) -> Self {
        Self {
            format: "wiim-rs-eq".into(),
            version: 1,
            plugin: plugin.key().into(),
            name: state.name.clone(),
            params: state.bands.clone(),
        }
    }
}

/// Parse an EQ curve to import: our JSON export, or an AutoEQ / Equalizer APO
/// `ParametricEQ.txt` (`Filter 1: ON PK Fc 105 Hz Gain -3.2 dB Q 0.70`). AutoEQ filters fill
/// parametric bands in order; unused bands are switched off. The preamp line is ignored.
pub fn parse_import(text: &str) -> Result<(EqPlugin, Vec<EqParam>), String> {
    let trimmed = text.trim();
    if trimmed.starts_with('{') {
        let e: EqExport = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
        if e.format != "wiim-rs-eq" {
            return Err(format!("unknown format `{}`", e.format));
        }
        let plugin = EqPlugin::ALL
            .into_iter()
            .find(|p| p.key() == e.plugin)
            .ok_or_else(|| format!("unknown plugin `{}`", e.plugin))?;
        return Ok((plugin, e.params));
    }
    let mut bands = Vec::new();
    for line in trimmed.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Filter") else {
            continue;
        };
        let Some((_, spec)) = rest.split_once(':') else {
            continue;
        };
        let tok: Vec<&str> = spec.split_whitespace().collect();
        if tok.first().is_some_and(|t| !t.eq_ignore_ascii_case("ON")) {
            continue;
        }
        let mode = match tok.get(1).map(|t| t.to_ascii_uppercase()).as_deref() {
            Some("PK" | "PEQ") => PeqMode::Peak,
            Some("LSC" | "LS" | "LSQ") => PeqMode::LowShelf,
            Some("HSC" | "HS" | "HSQ") => PeqMode::HighShelf,
            Some("LP" | "LPQ") => PeqMode::LowPass,
            Some("HP" | "HPQ") => PeqMode::HighPass,
            Some(other) => return Err(format!("unsupported filter type `{other}` in: {line}")),
            None => continue,
        };
        let value = |key: &str| -> Option<f64> {
            tok.iter()
                .position(|t| t.eq_ignore_ascii_case(key))
                .and_then(|i| tok.get(i + 1))
                .and_then(|v| v.parse().ok())
        };
        bands.push(PeqBand {
            mode,
            freq: value("Fc").ok_or_else(|| format!("missing Fc in: {line}"))?,
            gain: value("Gain").unwrap_or(0.0),
            q: value("Q").unwrap_or(0.71),
        });
    }
    if bands.is_empty() {
        return Err("no filters found (expected wiim-rs JSON or AutoEQ ParametricEQ.txt)".into());
    }
    if bands.len() > PEQ_BANDS {
        return Err(format!(
            "{} filters, but the device has {PEQ_BANDS} parametric bands",
            bands.len()
        ));
    }
    bands.resize(PEQ_BANDS, PeqBand::default());
    let params = bands
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.params(i))
        .collect();
    Ok((EqPlugin::Parametric, params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parametric_state() {
        let s: EqState = serde_json::from_str(
            r#"{"status":"OK","EQLevel":1,"source_name":"wifi","EQStat":"On","Name":"Warm Bass",
            "pluginURI":"http://moddevices.com/plugins/caps/EqNp","channelMode":"Stereo","EQBand":[
            {"index":0,"param_name":"a_mode","value":0.000},{"index":1,"param_name":"a_freq","value":120.000},
            {"index":2,"param_name":"a_q","value":0.710},{"index":3,"param_name":"a_gain","value":3.000},
            {"index":4,"param_name":"b_mode","value":-1.000}]}"#,
        )
        .unwrap();
        assert!(s.is_on());
        assert_eq!(s.plugin(), Some(EqPlugin::Parametric));
        let b = s.parametric_bands();
        assert_eq!(b.len(), PEQ_BANDS);
        assert_eq!(b[0].mode, PeqMode::LowShelf);
        assert_eq!(b[0].freq, 120.0);
        assert_eq!(b[1].mode, PeqMode::Off);
    }

    #[test]
    fn builds_json_commands() {
        let c = EqCommand::Load {
            source: "wifi".into(),
            plugin: EqPlugin::Graphic,
            name: "R&B \"x\"".into(),
        };
        assert_eq!(
            c.to_command_string(),
            r#"EQv2SourceLoad:{"Name":"R&B \"x\"","pluginURI":"http://moddevices.com/plugins/caps/Eq10HP","source_name":"wifi"}"#
        );
        let set = EqCommand::SetParams {
            source: "udisk".into(),
            plugin: EqPlugin::Parametric,
            params: PeqBand {
                mode: PeqMode::Peak,
                freq: 30_000.0,
                q: 1.0,
                gain: 3.0,
            }
            .params(1),
        };
        let s = set.to_command_string();
        assert!(s.starts_with("EQSetLV2SourceBand:{"));
        assert!(
            s.contains(r#"{"param_name":"b_freq","value":22000.0}"#),
            "{s}"
        );
    }

    #[test]
    fn peak_response_hits_gain_at_centre() {
        let b = PeqBand {
            mode: PeqMode::Peak,
            freq: 1000.0,
            q: 1.0,
            gain: 6.0,
        };
        assert!((b.response_db(1000.0) - 6.0).abs() < 0.05);
        assert!(b.response_db(20.0).abs() < 0.1);
        let shelf = PeqBand {
            mode: PeqMode::LowShelf,
            freq: 100.0,
            q: 0.71,
            gain: 4.0,
        };
        assert!((shelf.response_db(20.0) - 4.0).abs() < 0.3);
        assert!(shelf.response_db(10_000.0).abs() < 0.1);
    }

    #[test]
    fn imports_autoeq_and_round_trips_export() {
        let (plugin, params) = parse_import(
            "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\nFilter 2: ON PK Fc 2000 Hz Gain -3.2 dB Q 1.41\n",
        )
        .unwrap();
        assert_eq!(plugin, EqPlugin::Parametric);
        assert_eq!(params.len(), PEQ_BANDS * 4);
        let state = EqState {
            plugin_uri: plugin.uri().into(),
            bands: params,
            ..Default::default()
        };
        let b = state.parametric_bands();
        assert_eq!(b[0].mode, PeqMode::LowShelf);
        assert_eq!(b[1].gain, -3.2);
        assert_eq!(b[2].mode, PeqMode::Off);

        let text = serde_json::to_string(&EqExport::from_state(&state, plugin)).unwrap();
        let (p2, params2) = parse_import(&text).unwrap();
        assert_eq!(p2, plugin);
        assert_eq!(params2, state.bands);
        let (_, p) = parse_import("Filter 1: ON HPQ Fc 30 Hz Q 0.71").unwrap();
        assert_eq!(p[0].value, 5.0);
        assert!(parse_import("Filter 1: ON NO Fc 100 Hz").is_err());
    }

    #[test]
    fn mode_values_match_the_app() {
        for m in PeqMode::ALL {
            assert_eq!(PeqMode::from_value(m.value()), m);
        }
        assert_eq!(PeqMode::from_value(4.0), PeqMode::Off);
        let hp = PeqBand {
            mode: PeqMode::HighPass,
            freq: 100.0,
            q: 0.71,
            gain: 0.0,
        };
        assert!(hp.response_db(20.0) < -20.0);
        assert!(hp.response_db(5000.0).abs() < 0.1);
    }

    #[test]
    fn graphic_labels() {
        assert_eq!(graphic_band_label("band31hz"), "31");
        assert_eq!(graphic_band_label("band1kHz"), "1k");
    }
}
