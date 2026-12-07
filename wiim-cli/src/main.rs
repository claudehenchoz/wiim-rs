use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;
use wiim_proto::{Capabilities, Channel, Client, Command, PlaySource};

#[derive(Parser)]
#[command(
    name = "wiim",
    version,
    about = "Control WiiM / LinkPlay devices from the command line"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum AlarmsCmd {
    /// List the alarms.
    Show { ip: IpAddr },
    /// Add an alarm that plays a preset's queue (or line in).
    Add {
        ip: IpAddr,
        /// Local time, `HH:MM`.
        time: String,
        /// Preset number whose queue plays; omit with --line-in.
        #[arg(long)]
        preset: Option<u32>,
        #[arg(long)]
        line_in: bool,
        /// Repeat days, Monday first, e.g. `1111100`; omit to ring once.
        #[arg(long)]
        days: Option<String>,
        #[arg(long, default_value_t = 20)]
        volume: u8,
        /// Minutes it plays; 0 plays until stopped.
        #[arg(long, default_value_t = 30)]
        minutes: u32,
        #[arg(long)]
        disabled: bool,
        #[arg(long, default_value = "Alarm")]
        label: String,
    },
    /// Turn an alarm on or off.
    Enable {
        ip: IpAddr,
        name: String,
        #[arg(action = clap::ArgAction::Set)]
        on: bool,
    },
    /// Delete an alarm (`clock_N`).
    Delete { ip: IpAddr, name: String },
}

#[derive(Subcommand)]
enum PresetsCmd {
    /// List the preset keys.
    Show { ip: IpAddr },
    /// Exchange presets A and B (moving a preset to an empty number).
    Swap { ip: IpAddr, a: u32, b: u32 },
    /// Empty preset N.
    Clear { ip: IpAddr, n: u32 },
}

#[derive(Subcommand)]
enum QueueCmd {
    /// List the queue the device is playing.
    Show { ip: IpAddr },
    /// Play the queue from track N (1-based).
    Play { ip: IpAddr, index: u32 },
    /// Remove track N (1-based).
    Remove { ip: IpAddr, index: u32 },
    /// Move track FROM to position TO (1-based).
    Move { ip: IpAddr, from: u32, to: u32 },
}

#[derive(Subcommand)]
enum MediaCmd {
    /// List the media servers on the LAN.
    Servers,
    /// List a folder (default: the top). SERVER is part of its name, or its description URL.
    Browse {
        server: String,
        #[arg(default_value = wiim_upnp::ROOT)]
        id: String,
    },
    /// Play the tracks of folder ID on the device, from track N (1-based).
    Play {
        ip: IpAddr,
        server: String,
        id: String,
        #[arg(short, long, default_value_t = 1)]
        track: u32,
    },
}

#[derive(Subcommand)]
enum RadioCmd {
    /// Find stations by name (radio-browser.info), most listened first.
    Search {
        query: String,
        #[arg(short, long, default_value_t = 20)]
        limit: u32,
    },
    /// Play a station on the device: the best match for NAME, or a stream URL.
    Play { ip: IpAddr, station: String },
}

#[derive(Subcommand)]
enum Cmd {
    /// Find devices on the LAN (SSDP + mDNS).
    Discover {
        /// Search window in seconds.
        #[arg(short, long, default_value_t = 4)]
        seconds: u64,
    },
    /// Time read-only requests to one device: each endpoint cold and warm, 20 requests in
    /// sequence and in parallel, and whether an idle connection is kept.
    Bench {
        ip: IpAddr,
    },
    /// Device info (getStatusEx) and supported settings.
    Status {
        ip: IpAddr,
    },
    /// Current playback (getPlayerStatus + getMetaInfo).
    Player {
        ip: IpAddr,
    },
    /// UPnP description and AVTransport position.
    Upnp {
        ip: IpAddr,
    },
    /// The play queue (UPnP PlayQueue `CurrentQueue`).
    Queue {
        #[command(subcommand)]
        cmd: QueueCmd,
    },
    /// UPnP / DLNA media servers: browse them and play a folder.
    Media {
        #[command(subcommand)]
        cmd: MediaCmd,
    },
    /// Internet radio: find stations and play one.
    Radio {
        #[command(subcommand)]
        cmd: RadioCmd,
    },
    /// Preset keys (UPnP PlayQueue `GetKeyMapping` / `SetKeyMapping`).
    Presets {
        #[command(subcommand)]
        cmd: PresetsCmd,
    },
    /// Alarms (UPnP RenderingControl `GetAlarmQueue` / `SetAlarmQueue`).
    Alarms {
        #[command(subcommand)]
        cmd: AlarmsCmd,
    },
    /// Send a raw httpapi command, e.g. `wiim raw 192.168.1.5 EQGetList`.
    Raw {
        ip: IpAddr,
        command: String,
    },
    Play {
        ip: IpAddr,
    },
    Pause {
        ip: IpAddr,
    },
    Toggle {
        ip: IpAddr,
    },
    Next {
        ip: IpAddr,
    },
    Prev {
        ip: IpAddr,
    },
    /// Set volume 0-100.
    Vol {
        ip: IpAddr,
        level: u8,
    },
    /// Trigger a preset (1-12).
    Preset {
        ip: IpAddr,
        n: u8,
    },
    /// Switch input: wifi, bluetooth, line-in, line-in2, optical, coaxial, hdmi, usb, phono.
    Input {
        ip: IpAddr,
        source: String,
    },
    /// Multiroom groups.
    #[command(subcommand)]
    Group(GroupCmd),
    /// Device settings.
    #[command(subcommand)]
    Settings(SettingsCmd),
    /// Per-source EQ (graphic and parametric), presets, balance, import/export.
    #[command(subcommand)]
    Eq(EqCmd),
    /// Record raw responses of read-only commands as test fixtures.
    Dump {
        ip: IpAddr,
        #[arg(short, long, default_value = "fixtures")]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum GroupCmd {
    /// Show members, saved groups and sync settings of a (master) device.
    Show { ip: IpAddr },
    /// Make `slave` join the group led by `master`.
    Join { slave: IpAddr, master: IpAddr },
    /// Make a member leave its group.
    Leave { ip: IpAddr },
    /// Dissolve the group led by this master.
    Ungroup { master: IpAddr },
    /// Remove a member from the master's group.
    Kick { master: IpAddr, member: IpAddr },
    /// Set a member's volume via its master.
    Vol {
        master: IpAddr,
        member: IpAddr,
        level: u8,
    },
    /// Set a member's channel via its master: stereo, left, right.
    Channel {
        master: IpAddr,
        member: IpAddr,
        channel: String,
    },
    /// Activate a saved group on the master by id (see `group show`).
    Activate { master: IpAddr, group_id: String },
}

#[derive(clap::Args)]
struct EqTarget {
    ip: IpAddr,
    /// EQ source: wifi, bluetooth, line-in, line-in2, optical, co-axial, HDMI, udisk, phono.
    #[arg(short, long, default_value = "wifi")]
    source: String,
    /// graphic or parametric (default: the one active on the source).
    #[arg(short, long)]
    plugin: Option<String>,
}

#[derive(Subcommand)]
enum EqCmd {
    /// Show state and bands for a source.
    Show(EqTarget),
    /// List built-in and custom presets.
    Presets(EqTarget),
    /// Apply a preset (turns EQ on).
    Load {
        #[command(flatten)]
        t: EqTarget,
        name: String,
    },
    On(EqTarget),
    Off(EqTarget),
    /// Save the source's current curve as a custom preset.
    Save {
        #[command(flatten)]
        t: EqTarget,
        name: String,
    },
    Rename {
        #[command(flatten)]
        t: EqTarget,
        from: String,
        to: String,
    },
    Delete {
        #[command(flatten)]
        t: EqTarget,
        name: String,
    },
    /// Print the curve as wiim-rs JSON.
    Export(EqTarget),
    /// Apply a curve from a file: wiim-rs JSON or AutoEQ ParametricEQ.txt (turns EQ on).
    Import {
        #[command(flatten)]
        t: EqTarget,
        file: PathBuf,
    },
    /// Show or set left/right balance (-1.0 left … 1.0 right).
    Balance {
        ip: IpAddr,
        #[arg(allow_hyphen_values = true)]
        value: Option<f32>,
    },
}

#[derive(Subcommand)]
enum SettingsCmd {
    /// Show the current settings and which ones the model supports.
    Show { ip: IpAddr },
    /// Rename the device.
    Name { ip: IpAddr, name: String },
    /// Sleep timer in minutes (0 = off).
    Sleep { ip: IpAddr, minutes: u32 },
    /// Maximum volume 0-100.
    MaxVol { ip: IpAddr, level: u8 },
    /// Volume step per click: button, remote or cec.
    Step {
        ip: IpAddr,
        control: String,
        step: u8,
    },
    /// Voice prompts on or off.
    Prompts { ip: IpAddr, state: String },
    /// Restart the device.
    Reboot {
        ip: IpAddr,
        #[arg(long)]
        yes: bool,
    },
    /// Factory reset: erases all settings including Wi-Fi.
    Reset {
        ip: IpAddr,
        #[arg(long = "yes-erase-everything")]
        yes: bool,
    },
}

/// Read-only commands safe to capture as fixtures.
const DUMP_COMMANDS: &[&str] = &[
    "getStatusEx",
    "getPlayerStatus",
    "getMetaInfo",
    "getPresetInfo",
    "getShutdown",
    "EQGetList",
    "EQGetStat",
    "getNewAudioOutputHardwareMode",
    "multiroom:getSlaveList",
    "multiroom:getnamegrouplist",
    "GetSyncPlayExtraDelay",
    "getAudioInputEnable",
    "getAudioInputCapbility",
    "getAudioOutputCapbility",
    "getActiveSoundCardOutputMode",
    "getSoundCardModeSupportList",
    "getPowerModeTime",
    "getAlarmClock:0",
    "get_button_volume_step",
    "getLowPriorityPromptDisable",
    "wlanGetApListEx",
];

fn parse_source(s: &str) -> Result<PlaySource> {
    let s = s.to_ascii_lowercase();
    PlaySource::SWITCHABLE
        .into_iter()
        .find(|p| {
            p.switch_token().is_some_and(|t| t.eq_ignore_ascii_case(&s))
                || p.label().to_ascii_lowercase().replace(' ', "") == s.replace(['-', ' '], "")
        })
        .with_context(|| format!("unknown input `{s}`"))
}

fn fmt_ms(ms: i64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let client = |ip: IpAddr| Client::new(ip);
    match cli.cmd {
        Cmd::Discover { seconds } => {
            let started = std::time::Instant::now();
            let mut rx = wiim_discovery::discover(
                Duration::from_secs(seconds),
                Client::default_http(),
                Vec::new(),
            );
            let mut n = 0;
            while let Some(f) = rx.recv().await {
                n += 1;
                let caps = Capabilities::new(&f.status.project, &f.status.device_name);
                println!(
                    "{:>5} ms  {:<16} {:<24} {:<22} fw {:<14} {:?}  uuid {}",
                    started.elapsed().as_millis(),
                    f.ip,
                    f.name(),
                    caps.product_name()
                        .unwrap_or_else(|| f.status.project.clone()),
                    f.status.firmware,
                    f.via,
                    f.status.uuid
                );
            }
            if n == 0 {
                eprintln!(
                    "no devices found (check that this machine is on the same LAN/VLAN and multicast is allowed)"
                );
            }
        }
        Cmd::Bench { ip } => bench(ip).await,
        Cmd::Status { ip } => {
            let s = client(ip).status().await?;
            println!("{}", serde_json::to_string_pretty(&s)?);
            let caps = Capabilities::new(&s.project, &s.device_name);
            println!(
                "\nproduct: {}",
                caps.product_name().unwrap_or_else(|| "unknown".into())
            );
            use wiim_proto::SettingType::*;
            let all = [
                Eq,
                RoomCorrection,
                AudioOutput,
                AudioInput,
                Subwoofer,
                StereoPairSetup,
                ScreenSettings,
                StatusLight,
                Trigger,
                ChromecastAudio,
                Squeezelite,
                AlexaSettings,
                CenterSetup,
                SurroundSetup,
            ];
            let supported: Vec<_> = all
                .iter()
                .filter(|s| caps.supports(**s))
                .map(|s| s.key())
                .collect();
            println!("settings: {}", supported.join(", "));
        }
        Cmd::Player { ip } => {
            let c = client(ip);
            let p = c.player_status().await?;
            println!(
                "{:?}  {} — {} [{}]  {}/{}  vol {}{}  source {}",
                p.state(),
                p.artist,
                p.title,
                p.album,
                fmt_ms(p.curpos.unwrap_or(0)),
                fmt_ms(p.totlen.unwrap_or(0)),
                p.volume(),
                if p.is_muted() { " (muted)" } else { "" },
                p.source().label()
            );
            match c.meta_info().await {
                Ok(m) => println!("{}", serde_json::to_string_pretty(&m)?),
                Err(e) => eprintln!("getMetaInfo: {e}"),
            }
        }
        Cmd::Upnp { ip } => {
            let r = wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                .await?;
            let d = &r.description;
            println!(
                "{} | {} {} ({}) | {}",
                d.friendly_name, d.manufacturer, d.model_name, d.model_number, d.udn
            );
            for s in &d.services {
                println!("  {} -> {}", s.service_type, s.control_url);
            }
            println!(
                "transport: {}",
                r.transport_state().await.unwrap_or_else(|e| e.to_string())
            );
            println!("{:#?}", r.position_info().await);
        }
        Cmd::Queue { cmd } => {
            let ip = match &cmd {
                QueueCmd::Show { ip }
                | QueueCmd::Play { ip, .. }
                | QueueCmd::Remove { ip, .. }
                | QueueCmd::Move { ip, .. } => *ip,
            };
            let r = wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                .await?;
            match cmd {
                QueueCmd::Show { .. } => match r.current_queue().await? {
                    None => println!("no current queue"),
                    Some(q) => {
                        println!(
                            "{} · {} · {} tracks{}",
                            q.display_name(),
                            q.source,
                            q.total,
                            if q.can_move() { " · movable" } else { "" }
                        );
                        for t in &q.tracks {
                            let mark = if q.current == Some(t.index) { '>' } else { ' ' };
                            let dur = t
                                .duration
                                .map(|d| format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60))
                                .unwrap_or_default();
                            let title = if t.title.is_empty() { &t.url } else { &t.title };
                            println!("{mark}{:>4}  {title} — {}  {dur}", t.index, t.artist);
                        }
                    }
                },
                QueueCmd::Play { index, .. } => r.play_queue_index(index).await?,
                QueueCmd::Remove { index, .. } => r.remove_from_queue(index).await?,
                QueueCmd::Move { from, to, .. } => r.move_in_queue(from, to).await?,
            }
        }
        Cmd::Radio { cmd } => match cmd {
            RadioCmd::Search { query, limit } => {
                let list = wiim_radio::Directory::default()
                    .search(&query, limit)
                    .await?;
                if list.is_empty() {
                    println!("no stations found");
                }
                for s in list {
                    println!("{}  ({})  {}", s.name, s.summary(), s.url);
                }
            }
            RadioCmd::Play { ip, station } => {
                let (name, url, art) =
                    if station.starts_with("http://") || station.starts_with("https://") {
                        (station.clone(), station.clone(), String::new())
                    } else {
                        let s = wiim_radio::Directory::default()
                            .search(&station, 1)
                            .await?
                            .into_iter()
                            .next()
                            .ok_or_else(|| anyhow::anyhow!("no station named like {station:?}"))?;
                        (s.name, s.url, s.favicon)
                    };
                let r =
                    wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                        .await?;
                r.play_station(&name, &url, &art).await?;
                println!("playing {name}");
            }
        },
        Cmd::Media { cmd } => match cmd {
            MediaCmd::Servers => {
                let servers = wiim_discovery::discover_media_servers(Duration::from_secs(3)).await;
                if servers.is_empty() {
                    println!("no media servers found");
                }
                for s in servers {
                    println!(
                        "{}  ({})  {}",
                        s.name(),
                        s.description.model_name,
                        s.description.location
                    );
                }
            }
            MediaCmd::Browse { server, id } => {
                let s = media_server(&server).await?;
                let page = s.browse_all(&id, 500).await?;
                println!("{} · {} entries", s.name(), page.total);
                for e in &page.entries {
                    match e {
                        wiim_upnp::Entry::Folder(f) => println!(
                            "  [{}]  {}/{}",
                            f.id,
                            f.title,
                            f.children.map(|n| format!(" ({n})")).unwrap_or_default()
                        ),
                        wiim_upnp::Entry::Track(t) => {
                            let dur = t
                                .duration
                                .map(|d| format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60))
                                .unwrap_or_default();
                            println!("  {}  {} — {}  {dur}", t.id, t.title, t.artist);
                        }
                    }
                }
            }
            MediaCmd::Play {
                ip,
                server,
                id,
                track,
            } => {
                let s = media_server(&server).await?;
                let page = s.browse_all(&id, wiim_upnp::MAX_QUEUE).await?;
                let tracks: Vec<_> = page.tracks().cloned().collect();
                if tracks.is_empty() {
                    anyhow::bail!("folder {id} has no tracks");
                }
                // The folder's own title names the queue.
                let name = tracks
                    .iter()
                    .map(|t| t.album.as_str())
                    .find(|a| !a.is_empty())
                    .unwrap_or(s.name())
                    .to_string();
                let r =
                    wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                        .await?;
                r.play_tracks(&name, &id, &tracks, track).await?;
                println!("playing {} tracks of {name} from {track}", tracks.len());
            }
        },
        Cmd::Alarms { cmd } => {
            let ip = match &cmd {
                AlarmsCmd::Show { ip }
                | AlarmsCmd::Add { ip, .. }
                | AlarmsCmd::Enable { ip, .. }
                | AlarmsCmd::Delete { ip, .. } => *ip,
            };
            let r = wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                .await?;
            let alarms = r.alarms().await?;
            match cmd {
                AlarmsCmd::Show { .. } => {
                    if alarms.is_empty() {
                        println!("no alarms");
                    }
                    for a in &alarms {
                        println!(
                            "{}  {}  {}  days {}  {:?}  vol {}  {} s  {}",
                            a.name,
                            if a.enabled { "on " } else { "off" },
                            a.time.format("%a %Y-%m-%d %H:%M"),
                            a.days_mask(),
                            a.action,
                            a.volume,
                            a.play_secs,
                            a.alias
                        );
                    }
                }
                AlarmsCmd::Add {
                    time,
                    preset,
                    line_in,
                    days,
                    volume,
                    minutes,
                    disabled,
                    label,
                    ..
                } => {
                    let at = chrono::NaiveTime::parse_from_str(&time, "%H:%M")?;
                    let mut mask = [false; 7];
                    if let Some(d) = days {
                        anyhow::ensure!(d.len() == 7, "--days takes 7 digits, Monday first");
                        for (i, c) in d.chars().enumerate() {
                            mask[i] = c == '1';
                        }
                    }
                    let action = if line_in {
                        wiim_upnp::AlarmAction::LineIn
                    } else {
                        let n = preset
                            .ok_or_else(|| anyhow::anyhow!("give --preset N or --line-in"))?;
                        let keys = r.key_mapping().await?;
                        let k = keys
                            .get(n)
                            .filter(|k| !k.is_empty())
                            .ok_or_else(|| anyhow::anyhow!("preset {n} is empty"))?;
                        wiim_upnp::AlarmAction::PlayQueue(k.name.clone())
                    };
                    let name = wiim_upnp::free_alarm_name(&alarms)
                        .ok_or_else(|| anyhow::anyhow!("all alarm slots are used"))?;
                    let a = wiim_upnp::Alarm {
                        name: name.into(),
                        alias: label,
                        time: wiim_upnp::next_time(at, &mask, wiim_upnp::local_now()),
                        days: mask,
                        action,
                        volume,
                        play_secs: minutes * 60,
                        enabled: !disabled,
                    };
                    r.set_alarm(&a).await?;
                    println!("{name} set for {}", a.time.format("%a %Y-%m-%d %H:%M"));
                }
                AlarmsCmd::Enable { name, on, .. } => {
                    let mut a = alarms
                        .into_iter()
                        .find(|a| a.name == name)
                        .ok_or_else(|| anyhow::anyhow!("no alarm {name}"))?;
                    a.enabled = on;
                    a.reschedule(wiim_upnp::local_now());
                    r.set_alarm(&a).await?;
                }
                AlarmsCmd::Delete { name, .. } => r.delete_alarm(&name).await?,
            }
        }
        Cmd::Presets { cmd } => {
            let ip = match &cmd {
                PresetsCmd::Show { ip }
                | PresetsCmd::Swap { ip, .. }
                | PresetsCmd::Clear { ip, .. } => *ip,
            };
            let r = wiim_upnp::Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                .await?;
            let mut map = r.key_mapping().await?;
            match cmd {
                PresetsCmd::Show { .. } => {
                    for (i, k) in map.keys.iter().enumerate() {
                        if k.is_empty() {
                            println!("{:>3}  —", i + 1);
                        } else {
                            println!("{:>3}  {}  ({})", i + 1, k.display_name(), k.source);
                        }
                    }
                }
                PresetsCmd::Swap { a, b, .. } => {
                    anyhow::ensure!(map.swap(a, b), "no such presets");
                    r.set_key_mapping(&map).await?;
                }
                PresetsCmd::Clear { n, .. } => {
                    anyhow::ensure!(map.clear(n), "no such preset");
                    r.set_key_mapping(&map).await?;
                }
            }
        }
        Cmd::Raw { ip, command } => println!("{}", client(ip).send_raw(&command).await?),
        Cmd::Play { ip } => client(ip).exec(&Command::Resume).await?,
        Cmd::Pause { ip } => client(ip).exec(&Command::Pause).await?,
        Cmd::Toggle { ip } => client(ip).exec(&Command::TogglePlay).await?,
        Cmd::Next { ip } => client(ip).exec(&Command::Next).await?,
        Cmd::Prev { ip } => client(ip).exec(&Command::Previous).await?,
        Cmd::Vol { ip, level } => client(ip).exec(&Command::Volume(level)).await?,
        Cmd::Preset { ip, n } => client(ip).exec(&Command::PlayPreset(n)).await?,
        Cmd::Input { ip, source } => {
            client(ip)
                .exec(&Command::Switch(parse_source(&source)?))
                .await?
        }
        Cmd::Group(g) => group(g).await?,
        Cmd::Settings(s) => settings(s).await?,
        Cmd::Eq(e) => eq(e).await?,
        Cmd::Dump { ip, out } => {
            let c = client(ip);
            let project = c
                .status()
                .await
                .map(|s| s.project)
                .unwrap_or_else(|_| "unknown".into());
            let dir = out.join(&project);
            std::fs::create_dir_all(&dir)?;
            for cmd in DUMP_COMMANDS {
                let name = cmd.replace(':', "_");
                match c.send_raw(cmd).await {
                    Ok(body) => {
                        std::fs::write(dir.join(format!("{name}.txt")), &body)?;
                        println!("ok   {cmd}");
                    }
                    Err(e) => println!("fail {cmd}: {e}"),
                }
            }
            println!("wrote {}", dir.display());
        }
    }
    Ok(())
}

async fn group(cmd: GroupCmd) -> Result<()> {
    match cmd {
        GroupCmd::Show { ip } => {
            let c = Client::new(ip);
            let status = c.status().await?;
            if status.is_slave() {
                println!(
                    "{} is a member of the group led by {} ({})",
                    status.device_name, status.master_ip, status.master_uuid
                );
            }
            let slaves = c.slave_list().await?;
            println!(
                "members of {} (wmrm {}):",
                status.device_name, slaves.wmrm_version
            );
            if slaves.slave_list.is_empty() {
                println!("  (none)");
            }
            for s in &slaves.slave_list {
                println!(
                    "  {:<16} {:<24} vol {:>3}{}  {}",
                    s.ip,
                    s.name,
                    s.volume(),
                    if s.is_muted() { " muted" } else { "" },
                    s.channel()
                );
            }
            let groups = c.name_groups().await?;
            println!("saved groups (current: {:?}):", groups.current_group_id);
            for g in &groups.grouplist {
                let members: Vec<_> = g.slavelist.iter().map(|m| m.name.as_str()).collect();
                println!(
                    "  {}  {:?}  [{}]",
                    g.group_id,
                    g.group_name,
                    members.join(", ")
                );
            }
            println!("sync extra delay: {}", c.sync_play_extra_delay().await?);
        }
        GroupCmd::Join { slave, master } => {
            let r = Client::new(slave).send(&Command::JoinGroup(master)).await?;
            println!("{r}");
        }
        GroupCmd::Leave { ip } => println!("{}", Client::new(ip).send(&Command::LeaveGroup).await?),
        GroupCmd::Ungroup { master } => {
            println!("{}", Client::new(master).send(&Command::Ungroup).await?)
        }
        GroupCmd::Kick { master, member } => {
            println!(
                "{}",
                Client::new(master)
                    .send(&Command::SlaveKickout(member))
                    .await?
            )
        }
        GroupCmd::Vol {
            master,
            member,
            level,
        } => {
            println!(
                "{}",
                Client::new(master)
                    .send(&Command::SlaveVolume(member, level))
                    .await?
            )
        }
        GroupCmd::Channel {
            master,
            member,
            channel,
        } => {
            let ch = Channel::ALL
                .into_iter()
                .find(|c| c.label().eq_ignore_ascii_case(&channel))
                .with_context(|| format!("unknown channel `{channel}`"))?;
            println!(
                "{}",
                Client::new(master)
                    .send(&Command::SlaveChannel(member, ch))
                    .await?
            )
        }
        GroupCmd::Activate { master, group_id } => {
            let r = Client::new(master)
                .send(&Command::SetCurrentNameGroup(group_id))
                .await?;
            println!("{r}");
        }
    }
    Ok(())
}

fn on_off(s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        _ => anyhow::bail!("expected on or off, got `{s}`"),
    }
}

async fn settings(cmd: SettingsCmd) -> Result<()> {
    use wiim_proto::settings::{VolumeStepKind, output_mode_label};
    let exec = |ip: IpAddr, c: Command| async move { Client::new(ip).exec(&c).await };
    match cmd {
        SettingsCmd::Show { ip } => {
            let c = Client::new(ip);
            let st = c.status().await?;
            let caps = Capabilities::new(&st.project, &st.device_name);
            println!("{} ({})", st.device_name, st.project);
            let sleep = c.sleep_timer().await.unwrap_or(0);
            println!(
                "  sleep timer      {}",
                if sleep > 0 {
                    format!("{} min left", sleep.div_ceil(60))
                } else {
                    "off".into()
                }
            );
            println!("  max volume       {}", st.max_volume.unwrap_or(100));
            if let Ok(d) = c.low_priority_prompt_disabled().await {
                println!("  voice prompts    {}", if d { "off" } else { "on" });
            }
            for k in VolumeStepKind::ALL {
                if let Ok(n) = c.volume_step(k).await {
                    println!("  {:<16} {n} per click", format!("{} step", k.key()));
                }
            }
            if let Ok(a) = c.active_output().await {
                println!("  audio output     {}", output_mode_label(&a.mode));
            }
            if let Ok(i) = c.audio_inputs().await {
                let names: Vec<String> =
                    i.sources().iter().map(|s| s.label().into_owned()).collect();
                println!("  inputs           {}", names.join(", "));
            }
            if let Ok(p) = c.power_mode_time().await {
                println!(
                    "  standby after    {} s (power off {} s)",
                    p.standby.unwrap_or(0),
                    p.poweroff.unwrap_or(0)
                );
            }
            for slot in 0..3 {
                if let Ok(a) = c.alarm(slot).await
                    && a.enabled()
                {
                    println!("  alarm {}          {} {}", slot + 1, a.date, a.time);
                }
            }
            println!("supported settings:");
            for (group, items) in caps.grouped() {
                let names: Vec<&str> = items.iter().map(|s| s.label()).collect();
                println!(
                    "  {:<18} {}",
                    Capabilities::group_label(group),
                    names.join(", ")
                );
            }
        }
        SettingsCmd::Name { ip, name } => exec(ip, Command::SetDeviceName(name)).await?,
        SettingsCmd::Sleep { ip, minutes } => exec(ip, Command::SetShutdown(minutes * 60)).await?,
        SettingsCmd::MaxVol { ip, level } => exec(ip, Command::SetMaxVolume(level)).await?,
        SettingsCmd::Step { ip, control, step } => {
            let kind = VolumeStepKind::ALL
                .into_iter()
                .find(|k| k.key() == control.to_ascii_lowercase())
                .context("control must be button, remote or cec")?;
            exec(ip, Command::SetVolumeStep(kind, step)).await?
        }
        SettingsCmd::Prompts { ip, state } => {
            exec(ip, Command::SetLowPriorityPromptDisabled(!on_off(&state)?)).await?
        }
        SettingsCmd::Reboot { ip, yes } => {
            anyhow::ensure!(yes, "add --yes to restart the device");
            exec(ip, Command::Reboot).await?
        }
        SettingsCmd::Reset { ip, yes } => {
            anyhow::ensure!(
                yes,
                "factory reset erases all settings and Wi-Fi; add --yes-erase-everything"
            );
            exec(ip, Command::RestoreToDefault).await?
        }
    }
    Ok(())
}

/// Resolve the plugin: explicit, else the one active on the source, else graphic.
async fn eq_plugin(c: &Client, t: &EqTarget) -> Result<wiim_proto::eq::EqPlugin> {
    use wiim_proto::eq::EqPlugin;
    if let Some(p) = &t.plugin {
        return EqPlugin::ALL
            .into_iter()
            .find(|x| x.key().starts_with(&p.to_ascii_lowercase()))
            .context("plugin must be graphic or parametric");
    }
    let par = c.eq_state(&t.source, EqPlugin::Parametric).await;
    Ok(if par.is_ok_and(|s| s.is_on()) {
        EqPlugin::Parametric
    } else {
        EqPlugin::Graphic
    })
}

async fn eq(cmd: EqCmd) -> Result<()> {
    use wiim_proto::eq::{
        EqCommand, EqExport, EqPlugin, PeqMode, graphic_band_label, parse_import,
    };
    let target = match &cmd {
        EqCmd::Show(t) | EqCmd::Presets(t) | EqCmd::On(t) | EqCmd::Off(t) | EqCmd::Export(t) => {
            Some(t)
        }
        EqCmd::Load { t, .. }
        | EqCmd::Save { t, .. }
        | EqCmd::Rename { t, .. }
        | EqCmd::Delete { t, .. }
        | EqCmd::Import { t, .. } => Some(t),
        EqCmd::Balance { .. } => None,
    };
    let (c, plugin, source) = match target {
        Some(t) => {
            let c = Client::new(t.ip);
            let p = eq_plugin(&c, t).await?;
            (c, p, t.source.clone())
        }
        None => (
            Client::new(match &cmd {
                EqCmd::Balance { ip, .. } => *ip,
                _ => unreachable!(),
            }),
            EqPlugin::Graphic,
            String::new(),
        ),
    };
    let run = |e: EqCommand| {
        let c = c.clone();
        async move { c.exec(&Command::Eq(e)).await }
    };
    match cmd {
        EqCmd::Show(_) => {
            let s = c.eq_state(&source, plugin).await?;
            println!(
                "{} on {}: {}{}",
                plugin,
                source,
                if s.is_on() { "on" } else { "off" },
                if s.name.is_empty() {
                    String::new()
                } else {
                    format!(" (preset {})", s.name)
                }
            );
            match plugin {
                EqPlugin::Graphic => {
                    for (name, gain) in s.graphic_bands() {
                        println!("  {:>5} Hz  {gain:+.1} dB", graphic_band_label(&name));
                    }
                }
                EqPlugin::Parametric => {
                    for (i, b) in s.parametric_bands().iter().enumerate() {
                        if b.mode == PeqMode::Off {
                            println!("  {:>2}  off", i + 1);
                        } else {
                            println!(
                                "  {:>2}  {:<10} {:>8.1} Hz  Q {:<5.2} {}",
                                i + 1,
                                b.mode.to_string(),
                                b.freq,
                                b.q,
                                if b.mode.has_gain() {
                                    format!("{:+.1} dB", b.gain)
                                } else {
                                    String::new()
                                }
                            );
                        }
                    }
                }
            }
        }
        EqCmd::Presets(_) => {
            let l = c.eq_presets(plugin).await?;
            println!("{plugin} presets:");
            for p in &l.preset {
                println!("  {}", p.name);
            }
            if !l.custom.is_empty() {
                println!("custom:");
                for p in &l.custom {
                    println!("  {}", p.name);
                }
            }
        }
        EqCmd::Load { name, .. } => {
            run(EqCommand::Load {
                source,
                plugin,
                name,
            })
            .await?
        }
        EqCmd::On(_) => run(EqCommand::On { source, plugin }).await?,
        EqCmd::Off(_) => run(EqCommand::Off { source, plugin }).await?,
        EqCmd::Save { name, .. } => {
            run(EqCommand::Save {
                source,
                plugin,
                name,
            })
            .await?
        }
        EqCmd::Rename { from, to, .. } => run(EqCommand::Rename { plugin, from, to }).await?,
        EqCmd::Delete { name, .. } => run(EqCommand::Delete { plugin, name }).await?,
        EqCmd::Export(_) => {
            let s = c.eq_state(&source, plugin).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(&EqExport::from_state(&s, plugin))?
            );
        }
        EqCmd::Import { file, .. } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("reading {}", file.display()))?;
            let (plugin, params) = parse_import(&text).map_err(anyhow::Error::msg)?;
            run(EqCommand::SetParams {
                source,
                plugin,
                params,
            })
            .await?;
            println!("applied {plugin} curve");
        }
        EqCmd::Balance { value, .. } => match value {
            Some(v) => c.exec(&Command::SetBalance(v)).await?,
            None => println!("{}", c.balance().await?),
        },
    }
    Ok(())
}

/// A media server by description URL, or by part of its name.
async fn media_server(server: &str) -> anyhow::Result<wiim_upnp::MediaServer> {
    if server.starts_with("http://") || server.starts_with("https://") {
        return Ok(
            wiim_upnp::MediaServer::connect(wiim_upnp::shared_http().clone(), server).await?,
        );
    }
    let wanted = server.to_lowercase();
    wiim_discovery::discover_media_servers(Duration::from_secs(3))
        .await
        .into_iter()
        .find(|s| s.name().to_lowercase().contains(&wanted))
        .ok_or_else(|| anyhow::anyhow!("no media server named like {server:?}"))
}

/// Time read-only requests (`getStatusEx`, `getPlayerStatus`) to one device.
async fn bench(ip: IpAddr) {
    use std::time::Instant;
    const N: usize = 20;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let get = |http: reqwest::Client, url: String| async move {
        let t = Instant::now();
        let r = async { http.get(&url).send().await?.text().await }.await;
        (r.is_ok(), t.elapsed().as_secs_f64() * 1000.0)
    };
    let host = match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    };
    for base in [
        format!("https://{host}"),
        format!("https://{host}:4443"),
        format!("http://{host}"),
    ] {
        let url = |c: &str| format!("{base}/httpapi.asp?command={c}");
        let http = Client::default_http();
        let (ok, cold) = get(http.clone(), url("getStatusEx")).await;
        if !ok {
            println!("{base:<28} no answer ({cold:.0} ms)");
            continue;
        }
        let (_, warm) = get(http.clone(), url("getPlayerStatus")).await;
        println!("{base:<28} cold {cold:>6.0} ms   warm {warm:>5.0} ms");

        let t = Instant::now();
        for _ in 0..N {
            get(http.clone(), url("getPlayerStatus")).await;
        }
        println!("  {N} in sequence, one connection: {:>6.0} ms", ms(t));

        for fresh in [true, false] {
            let http = if fresh {
                Client::default_http()
            } else {
                http.clone()
            };
            let t = Instant::now();
            let tasks: Vec<_> = (0..N)
                .map(|_| tokio::spawn(get(http.clone(), url("getPlayerStatus"))))
                .collect();
            let mut failed = 0;
            for task in tasks {
                if !task.await.is_ok_and(|(ok, _)| ok) {
                    failed += 1;
                }
            }
            println!(
                "  {N} in parallel, {}: {:>6.0} ms ({failed} failed)",
                if fresh {
                    "new connections"
                } else {
                    "warm pool      "
                },
                ms(t)
            );
        }

        for idle in [2, 5, 15] {
            get(http.clone(), url("getPlayerStatus")).await;
            tokio::time::sleep(Duration::from_secs(idle)).await;
            let (_, after) = get(http.clone(), url("getPlayerStatus")).await;
            println!("  after {idle:>2} s idle: {after:>5.0} ms");
        }
    }
}
