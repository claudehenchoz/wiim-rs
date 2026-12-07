//! Built-in sample rooms (`--demo`, and screenshots of device screens). They match the
//! reference screens in `design/screens/`. Nothing here touches the network: commands
//! sent while in demo mode are applied to this local state instead.

use crate::app::Device;
use crate::eq::EqData;
use crate::settings::SettingsData;
use std::net::{IpAddr, Ipv4Addr};
use wiim_discovery::{Found, Via};
use wiim_proto::eq::{
    EqCommand, EqParam, EqPlugin, EqPresetEntry, EqPresetList, EqState, PEQ_BANDS, PeqBand, PeqMode,
};
use wiim_proto::settings::{ActiveOutput, AudioInput, PowerModeTime, VolumeStepKind};
use wiim_proto::types::MetaData;
use wiim_proto::types::{NameGroup, NameGroupMember, Slave};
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
            essid: "Home".into(),
            rssi: Some(-52),
            wlan_freq: Some(5180),
            max_volume: Some(80),
            group: Some(0),
            ..DeviceStatus::default()
        },
        description: None,
        via: Via::Manual,
        client: None,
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
    living.key_map = Some(key_map(&living.presets));
    living.alarms = Some(vec![wiim_upnp::Alarm {
        name: "clock_1".into(),
        alias: "Work days".into(),
        time: wiim_upnp::next_time(
            chrono::NaiveTime::from_hms_opt(7, 0, 0).unwrap_or_default(),
            &[true, true, true, true, true, false, false],
            wiim_upnp::local_now(),
        ),
        days: [true, true, true, true, true, false, false],
        action: wiim_upnp::AlarmAction::PlayQueue("BBC Radio 3".into()),
        volume: 18,
        play_secs: 30 * 60,
        enabled: true,
    }]);
    living.sleep = Some(0);
    living.eq = Some(eq("Evening"));
    living.settings = Some(settings(&[
        "wifi",
        "bluetooth",
        "line-in",
        "optical",
        "HDMI",
    ]));
    living.queue = Some(wiim_upnp::Queue {
        name: "Ambient 1: Music for Airports_#~2025-01-01 00:00:00".into(),
        source: "UPnPServer".into(),
        version: Some("2.0".into()),
        total: 4,
        current: Some(1),
        tracks: [
            ("1/1", 17 * 60 + 21),
            ("2/1", 8 * 60 + 20),
            ("1/2", 11 * 60 + 30),
            ("2/2", 6 * 60),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (title, secs))| wiim_upnp::QueueTrack {
            index: i as u32 + 1,
            title: title.into(),
            artist: "Brian Eno".into(),
            album: "Ambient 1: Music for Airports".into(),
            duration: Some(std::time::Duration::from_secs(secs)),
            ..Default::default()
        })
        .collect(),
    });

    // Kitchen: an Audio Pro A10 following the living room.
    let mut kitchen = Device::new(
        found(43, "Kitchen", "AudioPro_A10MkII_W", "demo-kitchen"),
        http.clone(),
    );
    kitchen.found.status.group = Some(1);
    kitchen.found.status.master_uuid = LEADER.into();
    kitchen.player = Some(player("play", 99));
    kitchen.settings = Some(settings(&["wifi", "bluetooth", "line-in"]));

    // Study: a WiiM Pro Plus with nothing playing.
    let mut study = Device::new(found(44, "Study", "WiiM_Pro_Plus", "demo-study"), http);
    study.player = Some(player("stop", -1));
    study.settings = Some(settings(&[
        "wifi",
        "bluetooth",
        "line-in",
        "optical",
        "coaxial",
    ]));

    kitchen.player.as_mut().unwrap().vol = Some(40);
    living.slaves = vec![slave(&kitchen)];
    living.name_groups = vec![
        name_group("demo-downstairs", "Downstairs", &[&kitchen]),
        name_group("demo-whole-home", "Whole home", &[&kitchen, &study]),
    ];

    vec![living, kitchen, study]
}

/// How a leader reports a member.
fn slave(d: &Device) -> Slave {
    Slave {
        name: d.name().to_string(),
        uuid: d.uuid().to_string(),
        ip: d.found.ip.to_string(),
        volume: d.player.as_ref().and_then(|p| p.vol),
        mute: Some(0),
        channel: Some(0),
        ..Slave::default()
    }
}

fn name_group(id: &str, name: &str, members: &[&Device]) -> NameGroup {
    NameGroup {
        group_name: name.into(),
        group_id: id.into(),
        slavelist: members
            .iter()
            .map(|d| NameGroupMember {
                name: d.name().to_string(),
                uuid: d.uuid().to_string(),
                ..NameGroupMember::default()
            })
            .collect(),
        ..NameGroup::default()
    }
}

/// Apply a command sent to the room at `ip` (grouping, volume) to the demo rooms.
pub fn apply_to(devices: &mut [Device], ip: IpAddr, cmd: &Command) {
    let Some(t) = devices.iter().position(|d| d.found.ip == ip) else {
        return;
    };
    let leave = |devices: &mut [Device], member: IpAddr| {
        for d in devices.iter_mut() {
            d.slaves.retain(|s| s.ip_addr() != Some(member));
            if d.found.ip == member {
                d.found.status.group = Some(0);
                d.found.status.master_uuid.clear();
            }
        }
    };
    match cmd {
        Command::JoinGroup(leader_ip) => {
            let Some(l) = devices.iter().position(|d| d.found.ip == *leader_ip) else {
                return;
            };
            let entry = slave(&devices[t]);
            let leader_uuid = devices[l].uuid().to_string();
            devices[t].found.status.group = Some(1);
            devices[t].found.status.master_uuid = leader_uuid;
            devices[l].slaves.push(entry);
        }
        Command::LeaveGroup => leave(devices, ip),
        Command::SlaveKickout(member) => leave(devices, *member),
        Command::Ungroup => {
            let members: Vec<IpAddr> = devices[t]
                .slaves
                .iter()
                .filter_map(|s| s.ip_addr())
                .collect();
            for m in members {
                leave(devices, m);
            }
        }
        Command::Volume(v) => {
            if let Some(p) = devices[t].player.as_mut() {
                p.vol = Some(*v as i64);
            }
        }
        Command::SlaveVolume(member, v) => {
            if let Some(s) = devices[t]
                .slaves
                .iter_mut()
                .find(|s| s.ip_addr() == Some(*member))
            {
                s.volume = Some(*v as i64);
            }
        }
        Command::SlaveChannel(member, c) => {
            if let Some(s) = devices[t]
                .slaves
                .iter_mut()
                .find(|s| s.ip_addr() == Some(*member))
            {
                s.channel = Some(*c as i64);
            }
        }
        Command::GroupVolume(v) => {
            if let Some(p) = devices[t].player.as_mut() {
                p.vol = Some(*v as i64);
            }
            for s in &mut devices[t].slaves {
                s.volume = Some(*v as i64);
            }
        }
        _ => {}
    }
}

fn settings(inputs: &[&str]) -> SettingsData {
    SettingsData {
        volume_steps: vec![(VolumeStepKind::Button, 2), (VolumeStepKind::Remote, 2)],
        prompts_disabled: Some(false),
        active_output: Some(ActiveOutput {
            mode: "AUDIO_OUTPUT_SPEAKER_MODE".into(),
            ..ActiveOutput::default()
        }),
        inputs: inputs
            .iter()
            .map(|m| AudioInput {
                mode: (*m).into(),
                enable: Some(1),
            })
            .collect(),
        status_light: Some(true),
        volume_light: Some(true),
        output_modes: vec![
            "AUDIO_OUTPUT_SPEAKER_MODE".into(),
            "AUDIO_OUTPUT_BT_SOURCE_MODE".into(),
        ],
        bt_history: Some(wiim_proto::bluetooth::BtList {
            list: vec![bt_device("Desk Headphones", "00:11:22:33:44:55")],
            ..Default::default()
        }),
        power: Some(PowerModeTime {
            idle: Some(15 * 60),
            ..PowerModeTime::default()
        }),
        ..SettingsData::default()
    }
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
        peq: {
            // A gentle sample curve, so the parametric editor shows every kind of row.
            let mut bands = vec![PeqBand::default(); PEQ_BANDS];
            let sample = [
                (PeqMode::HighPass, 30.0, 0.7, 0.0),
                (PeqMode::LowShelf, 90.0, 0.7, 3.0),
                (PeqMode::Peak, 2500.0, 1.4, -2.5),
                (PeqMode::HighShelf, 9000.0, 0.7, 1.5),
            ];
            for (band, (mode, freq, q, gain)) in bands.iter_mut().zip(sample) {
                *band = PeqBand {
                    mode,
                    freq,
                    q,
                    gain,
                };
            }
            bands
        },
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
        Command::SetDeviceName(n) => d.found.status.device_name = n.clone(),
        Command::SetMaxVolume(v) => d.found.status.max_volume = Some(*v as i64),
        Command::SetLowPriorityPromptDisabled(off) => {
            if let Some(s) = d.settings.as_mut() {
                s.prompts_disabled = Some(*off);
            }
        }
        Command::BtConnectSink(a) | Command::BtDisconnectSink(a) | Command::BtForget(a) => {
            if let Some(h) = d.settings.as_mut().and_then(|s| s.bt_history.as_mut()) {
                if !h.list.iter().any(|x| x.address == *a)
                    && let Some(f) = bt_found().into_iter().find(|x| x.address == *a)
                {
                    h.list.push(f);
                }
                match cmd {
                    Command::BtForget(_) => h.list.retain(|x| x.address != *a),
                    _ => {
                        let on = matches!(cmd, Command::BtConnectSink(_));
                        for x in &mut h.list {
                            x.connected = Some((on && x.address == *a) as i64);
                        }
                    }
                }
            }
        }
        Command::SetStatusLight(on) => {
            if let Some(s) = d.settings.as_mut() {
                s.status_light = Some(*on);
            }
        }
        Command::SetVolumeLight(on) => {
            if let Some(s) = d.settings.as_mut() {
                s.volume_light = Some(*on);
            }
        }
        Command::SetStandbyAfter(secs) => {
            if let Some(p) = d.settings.as_mut().and_then(|s| s.power.as_mut()) {
                p.idle = Some(*secs);
            }
        }
        Command::SetVolumeStep(kind, n) => {
            if let Some((_, v)) = d
                .settings
                .as_mut()
                .and_then(|s| s.volume_steps.iter_mut().find(|(k, _)| k == kind))
            {
                *v = *n;
            }
        }
        _ => {}
    }
}

/// The preset list for the sample presets: radio stations on keys 1–6, 12 keys in all.
fn key_map(presets: &[Preset]) -> wiim_upnp::KeyMap {
    let mut keys: Vec<wiim_upnp::PresetKey> = presets
        .iter()
        .map(|p| wiim_upnp::PresetKey {
            raw: format!(
                "<Name>{}</Name><Source>CustomRadio</Source><RoutineId>Empty</RoutineId>",
                p.name
            ),
            name: p.name.clone(),
            source: "CustomRadio".into(),
            content_type: "station".into(),
            ..Default::default()
        })
        .collect();
    keys.resize(12, wiim_upnp::PresetKey::empty());
    wiim_upnp::KeyMap { max: 33, keys }
}

/// Demo mode: make the preset keys follow an edited preset list.
pub fn sync_presets(d: &mut Device, map: &wiim_upnp::KeyMap) {
    d.presets = map
        .keys
        .iter()
        .enumerate()
        .filter(|(_, k)| !k.is_empty())
        .map(|(i, k)| Preset {
            number: Some(i as i64 + 1),
            name: k.display_name().to_string(),
            ..Preset::default()
        })
        .collect();
}

/// Media servers for demo mode and screenshots.
pub fn media_servers() -> Vec<wiim_upnp::MediaServer> {
    let server = |name: &str, model: &str, udn: &str| {
        let d = wiim_upnp::DeviceDescription {
            location: "http://192.168.1.20:8200/rootDesc.xml".into(),
            friendly_name: name.into(),
            model_name: model.into(),
            udn: udn.into(),
            services: vec![wiim_upnp::Service {
                service_type: wiim_upnp::CONTENT_DIRECTORY.into(),
                control_url: "/ctl/ContentDir".into(),
                event_sub_url: String::new(),
            }],
            ..Default::default()
        };
        wiim_upnp::MediaServer::from_description(wiim_upnp::shared_http().clone(), d)
    };
    [
        server(
            "Living room speaker:USB Disk",
            "WiiM Media Server",
            "uuid:demo-usb",
        ),
        server("Home NAS", "MinimServer", "uuid:demo-nas"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A folder of a demo media server, by object id.
pub fn media_page(id: &str) -> wiim_upnp::Page {
    use wiim_upnp::{Entry, Folder, MediaTrack};
    let folder = |id: &str, title: &str, n: u32| {
        Entry::Folder(Folder {
            id: id.into(),
            title: title.into(),
            children: Some(n),
            art: String::new(),
        })
    };
    let entries = match id {
        "0" => vec![folder("1", "Music", 4), folder("2", "Playlists", 2)],
        "1" => vec![
            folder("1$1", "Albums", 3),
            folder("1$2", "Artists", 3),
            folder("1$3", "Folders", 2),
            folder("1$4", "All music", 24),
        ],
        "1$1" => vec![
            folder("1$1$1", "Night Drive", 8),
            folder("1$1$2", "Low Tide", 10),
            folder("1$1$3", "Field Recordings", 6),
        ],
        "1$1$1" => [
            ("Rain & Neon", 252),
            ("Overpass", 201),
            ("Last Exit", 318),
            ("Tail Lights", 244),
            ("Sodium", 187),
            ("Night Bus", 276),
            ("Harbour Road", 233),
            ("Home by Four", 395),
        ]
        .iter()
        .enumerate()
        .map(|(i, (title, secs))| {
            Entry::Track(MediaTrack {
                id: format!("1$1$1${i}"),
                parent: "1$1$1".into(),
                title: (*title).into(),
                artist: "The Late Shift".into(),
                album: "Night Drive".into(),
                art: String::new(),
                url: format!("http://192.168.1.20:8200/MediaItems/{i}.flac"),
                duration: Some(std::time::Duration::from_secs(*secs)),
            })
        })
        .collect(),
        _ => Vec::new(),
    };
    wiim_upnp::Page {
        total: entries.len() as u32,
        entries,
    }
}

/// Radio stations for demo mode and screenshots.
pub fn stations() -> Vec<wiim_radio::Station> {
    [
        ("Harbour FM", "NL", "jazz,lounge", "MP3", 128),
        ("Static Bloom", "DE", "ambient,electronic", "AAC", 256),
        ("Night Market Radio", "GB", "eclectic,indie", "MP3", 320),
        ("Coastline Classical", "FR", "classical", "FLAC", 1411),
        ("Low Orbit", "US", "downtempo,chillout", "AAC", 128),
    ]
    .iter()
    .enumerate()
    .map(
        |(i, (name, country, tags, codec, bitrate))| wiim_radio::Station {
            id: format!("demo-{i}"),
            name: (*name).into(),
            url: format!("http://stream.example.net/{i}.mp3"),
            country: (*country).into(),
            tags: (*tags).into(),
            codec: (*codec).into(),
            bitrate: *bitrate,
            ..Default::default()
        },
    )
    .collect()
}

fn bt_device(name: &str, address: &str) -> wiim_proto::bluetooth::BtDevice {
    wiim_proto::bluetooth::BtDevice {
        name: name.into(),
        address: address.into(),
        connected: Some(0),
        role: wiim_proto::bluetooth::AUDIO_SINK.into(),
    }
}

/// What a demo Bluetooth scan finds.
pub fn bt_found() -> Vec<wiim_proto::bluetooth::BtDevice> {
    vec![bt_device("Kitchen Speaker", "00:11:22:33:44:66")]
}
