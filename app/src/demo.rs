//! Built-in sample rooms (`--demo`, and screenshots of device screens). They match the
//! reference screens in `design/screens/`. Nothing here touches the network: commands
//! sent while in demo mode are applied to this local state instead.

use crate::app::{Device, QueueItem};
use crate::eq::EqData;
use std::net::{IpAddr, Ipv4Addr};
use wiim_discovery::{Found, Via};
use wiim_proto::eq::{
    EqCommand, EqParam, EqPlugin, EqPresetEntry, EqPresetList, EqState, PEQ_BANDS, PeqBand,
};
use wiim_proto::types::MetaData;
use wiim_proto::{Command, DeviceStatus, LoopMode, PlaySource, PlayerStatus, Preset};

const LEADER: &str = "demo-living-room";

fn found(last_octet: u8, name: &str, project: &str, uuid: &str) -> Found {
    Found {
        ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, last_octet)),
        status: DeviceStatus {
            device_name: name.into(),
            project: project.into(),
            uuid: uuid.into(),
            firmware: "Linkplay.5.2.000000".into(),
            group: Some(0),
            ..DeviceStatus::default()
        },
        description: None,
        via: Via::Manual,
    }
}

fn player(status: &str, mode: i64) -> PlayerStatus {
    PlayerStatus {
        status_raw: status.into(),
        mode: Some(mode),
        loop_mode: Some(LoopMode::Sequential as i64),
        vol: Some(24),
        mute: Some(0),
        ..PlayerStatus::default()
    }
}

pub fn devices(http: reqwest::Client) -> Vec<Device> {
    // Living room: a WiiM Amp playing over Wi-Fi, leading a group with the kitchen.
    let mut living = Device::new(found(42, "Living room", "WiiM_AMP", LEADER), http.clone());
    living.player = Some(PlayerStatus {
        title: "1/1".into(),
        artist: "Brian Eno".into(),
        album: "Ambient 1: Music for Airports".into(),
        curpos: Some(252_000),
        totlen: Some(252_000 + 789_000),
        loop_mode: Some(LoopMode::RepeatAll as i64),
        vol: Some(32),
        ..player("play", 10)
    });
    living.meta = Some(MetaData {
        sample_rate: "44100".into(),
        bit_depth: "16".into(),
        ..MetaData::default()
    });
    living.inputs = vec![
        PlaySource::Network,
        PlaySource::Bluetooth,
        PlaySource::LineIn,
        PlaySource::Optical,
        PlaySource::Hdmi,
    ];
    living.presets = [
        "Radio Paradise",
        "BBC Radio 3",
        "Ambient Sleeping Pill",
        "SomaFM Drone Zone",
        "Jazz24",
        "NTS 1",
    ]
    .iter()
    .enumerate()
    .map(|(i, name)| Preset {
        number: Some(i as i64 + 1),
        name: (*name).into(),
        ..Preset::default()
    })
    .collect();
    living.sleep = Some(0);
    living.eq = Some(eq("Evening"));
    living.queue = [
        ("1/1", 17 * 60 + 21, true),
        ("2/1", 8 * 60 + 20, false),
        ("1/2", 11 * 60 + 30, false),
        ("2/2", 6 * 60, false),
    ]
    .into_iter()
    .map(|(title, secs, current)| QueueItem {
        title: title.into(),
        artist: "Brian Eno".into(),
        secs,
        current,
    })
    .collect();

    // Kitchen: an Audio Pro A10 following the living room.
    let mut kitchen = Device::new(
        found(43, "Kitchen", "AudioPro_A10MkII_W", "demo-kitchen"),
        http.clone(),
    );
    kitchen.found.status.group = Some(1);
    kitchen.found.status.master_uuid = LEADER.into();
    kitchen.player = Some(player("play", 99));

    // Study: a WiiM Pro Plus with nothing playing.
    let mut study = Device::new(found(44, "Study", "WiiM_Pro_Plus", "demo-study"), http);
    study.player = Some(player("stop", -1));

    vec![living, kitchen, study]
}

/// Graphic EQ bands, as the firmware names them.
const BANDS: [&str; 10] = [
    "band31hz",
    "band63hz",
    "band125hz",
    "band250hz",
    "band500hz",
    "band1khz",
    "band2khz",
    "band4khz",
    "band8khz",
    "band16khz",
];

/// The sample presets and their curves (from the reference screen).
const PRESETS: [(&str, [f64; 10]); 4] = [
    ("Flat", [0.0; 10]),
    (
        "Evening",
        [3.0, 2.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 1.5, 2.0],
    ),
    (
        "Vocal",
        [-2.0, -1.0, 0.0, 1.0, 2.5, 3.0, 2.0, 1.0, 0.0, -1.0],
    ),
    (
        "Bass boost",
        [6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
];
const CUSTOM: (&str, [f64; 10]) = (
    "Custom",
    [2.0, 1.5, 0.0, -0.5, 0.0, 1.0, 2.0, 3.0, 2.5, 1.0],
);

fn curve(name: &str) -> Option<[f64; 10]> {
    PRESETS
        .iter()
        .chain([&CUSTOM])
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

fn eq(preset: &str) -> EqData {
    let geq: Vec<(String, f64)> = BANDS
        .iter()
        .zip(curve(preset).unwrap_or_default())
        .map(|(b, v)| (b.to_string(), v))
        .collect();
    let entry = |name: &str| EqPresetEntry {
        name: name.into(),
        ..EqPresetEntry::default()
    };
    EqData {
        source: "wifi".into(),
        plugin: EqPlugin::Graphic,
        on: true,
        state: EqState {
            source_name: "wifi".into(),
            stat: "On".into(),
            name: preset.into(),
            plugin_uri: EqPlugin::Graphic.uri().into(),
            channel_mode: "Stereo".into(),
            bands: geq
                .iter()
                .map(|(n, v)| EqParam {
                    param_name: n.clone(),
                    value: *v,
                })
                .collect(),
        },
        geq,
        peq: vec![PeqBand::default(); PEQ_BANDS],
        presets: EqPresetList {
            preset: PRESETS.iter().map(|(n, _)| entry(n)).collect(),
            custom: vec![entry(CUSTOM.0)],
        },
        has_parametric: true,
        balance: Some(0.0),
    }
}

/// Apply an EQ command to the local demo EQ state.
pub fn apply_eq(e: &mut EqData, cmd: &Command) {
    let Command::Eq(c) = cmd else {
        if let Command::SetBalance(b) = cmd {
            e.balance = Some(*b);
        }
        return;
    };
    match c {
        EqCommand::On { plugin, .. } => {
            e.on = true;
            e.plugin = *plugin;
        }
        EqCommand::Off { .. } => e.on = false,
        EqCommand::Load { name, .. } => {
            if let Some(c) = curve(name) {
                for ((_, v), x) in e.geq.iter_mut().zip(c) {
                    *v = x;
                }
            }
            e.state.name = name.clone();
            e.on = true;
        }
        EqCommand::SetParams { plugin, params, .. } => {
            e.on = true;
            e.plugin = *plugin;
            if *plugin == EqPlugin::Graphic {
                for p in params {
                    if let Some((_, v)) = e.geq.iter_mut().find(|(n, _)| *n == p.param_name) {
                        *v = p.value;
                    }
                }
                // An edited curve no longer matches a saved preset.
                e.state.name.clear();
            }
        }
        EqCommand::Save { name, .. } => {
            if !e.presets.custom.iter().any(|p| p.name == *name) {
                e.presets.custom.push(EqPresetEntry {
                    name: name.clone(),
                    ..EqPresetEntry::default()
                });
            }
            e.state.name = name.clone();
        }
        EqCommand::Delete { name, .. } => {
            e.presets.custom.retain(|p| p.name != *name);
            e.state.name.clear();
        }
        _ => {}
    }
}

/// Apply a command to the local demo state.
pub fn apply(d: &mut Device, cmd: &Command) {
    let Some(p) = d.player.as_mut() else { return };
    match cmd {
        Command::Pause => p.status_raw = "pause".into(),
        Command::Resume | Command::TogglePlay => p.status_raw = "play".into(),
        Command::Volume(v) => p.vol = Some(*v as i64),
        Command::Mute(m) => p.mute = Some(*m as i64),
        Command::Loop(l) => p.loop_mode = Some(*l as i64),
        Command::Seek(s) => p.curpos = Some(*s as i64 * 1000),
        Command::Switch(src) => {
            p.mode = Some(match src {
                PlaySource::Bluetooth => 41,
                PlaySource::LineIn => 40,
                PlaySource::Optical => 43,
                PlaySource::Hdmi => 49,
                _ => 10,
            })
        }
        Command::SetShutdown(s) => d.sleep = Some(*s),
        _ => {}
    }
}
