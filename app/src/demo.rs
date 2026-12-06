//! Built-in sample rooms (`--demo`, and screenshots of device screens). They match the
//! reference screens in `design/screens/`. Nothing here touches the network: commands
//! sent while in demo mode are applied to this local state instead.

use crate::app::{Device, QueueItem};
use std::net::{IpAddr, Ipv4Addr};
use wiim_discovery::{Found, Via};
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
