//! Application state and update logic (Elm architecture).
//!
//! Nothing blocks before the first frame: discovery runs as a background task that streams
//! devices in, and the selected device is polled once per second. Group topology (which
//! device leads which) is refreshed for all devices every few seconds.

use iced::futures::stream;
use iced::time::Instant;
use iced::widget::image;
use iced::{Animation, Subscription, Task, Theme, keyboard, mouse};
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::time::Duration;
use wiim_discovery::Found;
use wiim_proto::types::MetaData;
use wiim_proto::{
    Capabilities, Client, Command, DeviceStatus, LoopMode, NameGroup, PlaySource, PlayerStatus,
    Preset, Slave,
};

/// Which screen to open, from `--screen` / `--screenshot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    NowPlaying,
    Sound,
    Library,
    Settings,
    Rooms,
    Compact,
    Gallery,
}

impl Screen {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "now-playing" | "main" => Self::NowPlaying,
            "sound" | "eq" => Self::Sound,
            "library" => Self::Library,
            "settings" => Self::Settings,
            "rooms" | "group-rooms" => Self::Rooms,
            "compact" | "remote" => Self::Compact,
            "gallery" => Self::Gallery,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::NowPlaying => "now-playing",
            Self::Sound => "sound",
            Self::Library => "library",
            Self::Settings => "settings",
            Self::Rooms => "rooms",
            Self::Compact => "compact",
            Self::Gallery => "gallery",
        }
    }
}

/// Command-line options.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub screen: Option<Screen>,
    /// Render `screen`, save it to `target/screens/` and exit.
    pub screenshot: bool,
    /// Forced theme; `None` follows the OS.
    pub mode: Option<crate::theme::Mode>,
    /// Show built-in sample rooms instead of discovering devices (implied by
    /// `--screenshot` of a device screen, so captures are deterministic and offline).
    pub demo: bool,
    /// Screenshots of device screens use the real devices.
    pub live: bool,
    /// Window size override.
    pub size: Option<(f32, f32)>,
}

const DISCOVERY_WINDOW: Duration = Duration::from_secs(4);
const TOPOLOGY_INTERVAL: Duration = Duration::from_secs(4);
/// A released-only slider changed without a drag (arrow keys, Ctrl+wheel) is sent after this.
const SETTLE: Duration = Duration::from_millis(500);
/// Volume sends are debounced by this much while dragging.
const VOLUME_DEBOUNCE: Duration = Duration::from_millis(80);
/// The firmware needs a moment to settle a group change.
const GROUP_SETTLE: Duration = Duration::from_millis(1500);
/// How long a notice stays: information, then errors.
const NOTICE_INFO: Duration = Duration::from_secs(5);
const NOTICE_ERROR: Duration = Duration::from_secs(10);
/// A room is shown as unreachable after this many failed polls in a row (one miss is common
/// while the DSP reloads after an EQ write).
const MISSES_OFFLINE: u8 = 2;
/// Cover art fades in over this long.
const COVER_FADE: Duration = Duration::from_millis(180);
/// Covers kept in memory.
const ART_CACHE: usize = 64;
/// The elapsed time runs on locally for at most this long after the last poll.
const POSITION_RUN: f32 = 3.0;
/// A chosen input shows as current for this many polls while the device switches.
const INPUT_POLLS: u8 = 5;
/// Volume change per arrow key press or wheel notch.
const VOLUME_STEP: i16 = 2;

pub struct Device {
    pub found: Found,
    pub client: Client,
    pub caps: Capabilities,
    pub product: String,
    pub player: Option<PlayerStatus>,
    pub meta: Option<MetaData>,
    /// Track signature the current `meta` belongs to.
    pub meta_key: String,
    pub presets: Vec<Preset>,
    pub art_url: Option<String>,
    pub error: Option<String>,
    /// Group members, when this device leads a group.
    pub slaves: Vec<Slave>,
    /// Saved groups stored on this device.
    pub name_groups: Vec<NameGroup>,
    /// Inputs this model actually has (empty until loaded).
    pub inputs: Vec<PlaySource>,
    pub settings: Option<crate::settings::SettingsData>,
    pub eq: Option<crate::eq::EqData>,
    /// Sleep timer: remaining seconds (`0` = off), once loaded.
    pub sleep: Option<u32>,
    /// The queue the room is playing (UPnP PlayQueue), once read; `None` when it has none.
    pub queue: Option<wiim_upnp::Queue>,
    /// The room has answered in this run. A room remembered from last time is listed
    /// before it has; it is dropped if it still hasn't when the search ends.
    confirmed: bool,
    /// UPnP connection, kept after the first queue call.
    pub renderer: Option<wiim_upnp::Renderer>,
    /// The preset list (UPnP `GetKeyMapping`), read when the Presets editor opens.
    pub key_map: Option<wiim_upnp::KeyMap>,
    /// Alarms (UPnP `GetAlarmQueue`), read when the Alarms editor opens.
    pub alarms: Option<Vec<wiim_upnp::Alarm>>,
    /// Polls that failed in a row.
    misses: u8,
    /// When `player` was last read, to run the elapsed time on between polls.
    polled_at: Option<Instant>,
    /// An input chosen here, shown as current while the device switches (with polls left).
    pending_input: Option<(PlaySource, u8)>,
    /// The cover on screen and its URL. It stays until the next track's cover has loaded.
    pub cover: Option<image::Handle>,
    cover_url: Option<String>,
    /// The cover it replaced, drawn underneath while the new one fades in.
    pub prev_cover: Option<image::Handle>,
    cover_fade: Animation<bool>,
}

impl Device {
    pub fn new(found: Found, http: reqwest::Client) -> Self {
        // The client that found the device has its connection open already.
        let client = found
            .client
            .clone()
            .unwrap_or_else(|| Client::with_http(found.ip, http));
        let caps = Capabilities::new(&found.status.project, &found.status.device_name);
        // The bundled product table writes "AudioPro"; the brand is two words.
        let product = caps
            .product_name()
            .unwrap_or_else(|| found.status.project.clone())
            .replace("AudioPro", "Audio Pro");
        Self {
            found,
            client,
            caps,
            product,
            player: None,
            meta: None,
            meta_key: String::new(),
            presets: Vec::new(),
            art_url: None,
            error: None,
            slaves: Vec::new(),
            name_groups: Vec::new(),
            inputs: Vec::new(),
            settings: None,
            eq: None,
            sleep: None,
            queue: None,
            confirmed: true,
            renderer: None,
            key_map: None,
            alarms: None,
            misses: 0,
            polled_at: None,
            pending_input: None,
            cover: None,
            cover_url: None,
            prev_cover: None,
            cover_fade: Animation::new(true),
        }
    }

    /// Record a failed poll; the room counts as unreachable after a few in a row.
    fn missed(&mut self, error: String) {
        self.misses = self.misses.saturating_add(1);
        if self.misses >= MISSES_OFFLINE {
            self.error = Some(error);
        }
    }

    fn answered(&mut self) {
        self.confirmed = true;
        self.misses = 0;
        self.error = None;
    }

    pub fn is_offline(&self) -> bool {
        self.error.is_some()
    }

    /// Playback position in seconds: the polled position, run on while playing so the clock
    /// doesn't stall when a poll is late.
    pub fn position(&self, now: Instant) -> f32 {
        let Some(p) = &self.player else {
            return 0.0;
        };
        let base = p.curpos.unwrap_or(0).max(0) as f32 / 1000.0;
        let total = p.totlen.unwrap_or(0).max(0) as f32 / 1000.0;
        let run = match self.polled_at {
            Some(t) if self.is_playing() => now
                .saturating_duration_since(t)
                .as_secs_f32()
                .min(POSITION_RUN),
            _ => 0.0,
        };
        if total > 0.0 {
            (base + run).min(total)
        } else {
            base + run
        }
    }

    /// The input to show as selected: one just chosen here, else what the device reports.
    pub fn input(&self) -> Option<PlaySource> {
        self.pending_input
            .map(|(s, _)| s)
            .or_else(|| self.player.as_ref().map(input_of))
    }

    /// Show `cover` (with its URL), fading it in over the one before; `None` clears it.
    fn set_cover(&mut self, cover: Option<(String, image::Handle)>, now: Instant) {
        match cover {
            Some((url, _)) if self.cover_url.as_deref() == Some(url.as_str()) => {}
            Some((url, handle)) => {
                self.prev_cover = self.cover.replace(handle);
                self.cover_url = Some(url);
                self.cover_fade = Animation::new(false)
                    .duration(COVER_FADE)
                    .easing(iced::animation::Easing::EaseOut)
                    .go(true, now);
            }
            None => {
                self.cover = None;
                self.prev_cover = None;
                self.cover_url = None;
            }
        }
    }

    /// Opacity of the cover while it fades in (1 once it has).
    pub fn cover_opacity(&self, now: Instant) -> f32 {
        self.cover_fade.interpolate(0.0, 1.0, now)
    }

    pub fn id(&self) -> String {
        self.found.id()
    }

    pub fn name(&self) -> &str {
        self.found.name()
    }

    pub fn uuid(&self) -> &str {
        &self.found.status.uuid
    }

    pub fn is_slave(&self) -> bool {
        self.found.status.is_slave()
    }

    pub fn is_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.state() == wiim_proto::PlaybackState::Playing)
    }
}

/// The source as the user thinks of it: streams over the network are "Wi-Fi".
pub fn input_of(p: &PlayerStatus) -> PlaySource {
    match p.source() {
        PlaySource::AirPlay
        | PlaySource::Dlna
        | PlaySource::Spotify
        | PlaySource::TidalConnect
        | PlaySource::Other(_) => PlaySource::Network,
        s => s,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

/// The one-line message at the bottom of the window. It clears itself.
#[derive(Debug, Clone)]
pub struct Notice {
    pub text: String,
    pub kind: NoticeKind,
    shown: Instant,
}

impl Notice {
    fn expired(&self, now: Instant) -> bool {
        let life = match self.kind {
            NoticeKind::Info => NOTICE_INFO,
            NoticeKind::Error => NOTICE_ERROR,
        };
        now.saturating_duration_since(self.shown) >= life
    }
}

/// An error's detail in plain words: network failures all read "the room didn't answer".
fn brief(detail: &str) -> String {
    let lower = detail.to_lowercase();
    let network = [
        "error sending request",
        "timed out",
        "timeout",
        "connection",
        "connect",
        "dns",
    ];
    if network.iter().any(|n| lower.contains(n)) {
        return "the room didn't answer".into();
    }
    detail.trim().trim_end_matches('.').to_string()
}

/// "change the volume", for "Couldn't change the volume: …".
fn describe(cmd: &Command) -> &'static str {
    match cmd {
        Command::Volume(_) | Command::SlaveVolume(..) | Command::GroupVolume(_) => {
            "change the volume"
        }
        Command::Mute(_) => "change mute",
        Command::Pause | Command::Resume | Command::TogglePlay => "play or pause",
        Command::Next | Command::Previous => "skip the track",
        Command::Seek(_) => "move to that position",
        Command::Loop(_) => "change shuffle or repeat",
        Command::Switch(_) => "switch the input",
        Command::PlayPreset(_) => "play the preset",
        Command::SetShutdown(_) => "set the sleep timer",
        Command::JoinGroup(_) => "join the group",
        Command::Ungroup | Command::LeaveGroup | Command::SlaveKickout(_) => "change the group",
        Command::SlaveChannel(..) => "change the channel",
        Command::SetCurrentNameGroup(_) => "start the saved group",
        Command::Reboot => "restart the room",
        Command::RestoreToDefault => "reset the room",
        _ => "change that setting",
    }
}

/// A slider that only sends on release, for [`Message::Settle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    Seek,
    GroupVolume,
    MemberVolume,
    MaxVolume,
    Balance,
    Graphic(usize),
    Peq(usize),
}

/// A group change in progress, shown on its button until the topology settles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupBusy {
    /// The room (by IP) joining a group.
    Join(IpAddr),
    /// The leader whose group is being dissolved.
    Ungroup(IpAddr),
    /// The member being removed.
    Remove(IpAddr),
    /// The saved group being started.
    Saved(String),
}

fn track_key(p: &PlayerStatus) -> String {
    format!(
        "{}\u{1}{}\u{1}{}\u{1}{:?}",
        p.title, p.artist, p.album, p.mode
    )
}

pub struct App {
    pub devices: Vec<Device>,
    pub selected: Option<String>,
    pub discovering: bool,
    pub manual_ip: String,
    /// The message at the bottom of the window; set with [`App::info`] and [`App::fail`].
    pub notice: Option<Notice>,
    /// Volume being dragged (sent on release).
    pub volume_drag: Option<u8>,
    /// Seek position being dragged, in seconds.
    pub seek_drag: Option<f32>,
    art_cache: HashMap<String, image::Handle>,
    /// Cached cover URLs, oldest first, so the cache can drop the oldest.
    art_order: VecDeque<String>,
    /// Group volume being dragged: (leader, value).
    pub group_volume_drag: Option<(IpAddr, u8)>,
    /// A member's volume being dragged.
    pub member_volume_drag: Option<(IpAddr, u8)>,
    pub tab: Tab,
    pub rename_text: String,
    pub max_volume_drag: Option<u8>,
    /// A destructive action awaiting confirmation.
    pub confirm: Option<Confirm>,
    /// The settings row whose editor is open.
    pub settings_detail: Option<crate::settings::Detail>,
    pub eq_source: Option<crate::eq::EqSource>,
    /// Plugin to show when EQ is off for the source.
    pub eq_prefer: Option<wiim_proto::eq::EqPlugin>,
    pub eq_save_name: String,
    /// The equaliser couldn't be read; the page offers Retry.
    pub eq_failed: bool,
    pub presets_failed: bool,
    pub alarms_failed: bool,
    pub balance_drag: Option<f32>,
    /// Light or dark; follows the OS unless forced on the command line.
    pub mode: crate::theme::Mode,
    mode_forced: bool,
    /// Showing the component gallery instead of the device UI.
    pub gallery: Option<crate::gallery::State>,
    /// Screen to capture and exit, when started with `--screenshot`.
    screenshot: Option<Screen>,
    /// Sample rooms, no network.
    pub demo: bool,
    /// The "Add device by IP" field is open.
    pub adding_device: bool,
    /// Bumped on every volume drag step; a debounced send only goes out if it still matches.
    volume_seq: u64,
    /// Bumped by every command. A poll answers for the epoch it started in, and an answer
    /// from an older epoch is dropped: it may show the state from before the command.
    /// The room open when the app last ran; it is opened again when discovery finds it.
    last_room: Option<String>,
    /// The user picked a room in this run, so discovery no longer changes the selection.
    room_chosen: bool,
    /// The drawn PEQ response curve; cleared when the curve, the room or the theme changes.
    pub eq_graph: iced::widget::canvas::Cache,
    /// What the remembered-rooms file holds: each room's id, address and name.
    rooms_saved: Vec<(String, IpAddr, String)>,
    poll_epoch: u64,
    /// The epoch of the poll that is out, if any.
    poll_in_flight: Option<u64>,
    /// Bumped by every change of a release-only slider; see [`Message::Settle`].
    settle_seq: u64,
    /// The left mouse button is down (a slider may be mid-drag).
    pointer_down: bool,
    /// The time views draw with: updated by polls and, while something animates, each frame.
    pub now: Instant,
    /// A group change waiting for the topology to settle.
    pub group_busy: Option<GroupBusy>,
    /// Up next shows move and remove buttons.
    pub queue_editing: bool,
    /// The Bluetooth output editor's scan and pending action.
    pub bt: crate::bluetooth::BtState,
    /// The alarm being added or edited.
    pub alarm_form: Option<crate::alarms::AlarmForm>,
    /// The Library tab: media servers and the open folder.
    pub library: crate::library::Library,
    topology_in_flight: usize,
    http: reqwest::Client,
}

#[derive(Debug, Clone)]
pub enum Message {
    Discovered(Found),
    DiscoveryFinished,
    Rescan,
    ManualIpChanged(String),
    AddManual,
    ManualResult(String, Option<Found>),
    Select(String),
    Tick,
    /// Player status of the selected room, with the poll epoch it was read in.
    Polled(String, u64, Result<PlayerStatus, String>),
    Meta(String, String, Option<MetaData>),
    Presets(String, Vec<Preset>),
    ArtLoaded(String, Option<image::Handle>),
    Send(Command),
    /// A command finished; the text names what it was doing ("change the volume").
    Sent(&'static str, Result<(), String>),
    /// Nothing to do (a background read that found nothing new).
    Noop,
    TogglePlay,
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    VolumeDrag(u8),
    /// Debounced volume send during a drag (sequence number).
    VolumeCommit(u64),
    VolumeRelease,
    /// Mouse wheel over the volume slider, in notches (positive = louder).
    VolumeWheel(f32),
    /// A release-only slider changed a moment ago; send it unless a drag is under way.
    Settle(Slider, u64),
    /// The left mouse button went down or up.
    Pointer(bool),
    /// A key press no widget used.
    Key(keyboard::Key, keyboard::Modifiers),
    /// A frame, while something animates.
    Frame(Instant),
    NoticeTick,
    DismissNotice,
    /// Player status of a device other than the selected one (sidebar state).
    BackgroundPolled(String, Option<PlayerStatus>),
    SleepLoaded(String, Option<u32>),
    CycleSleep,
    ToggleAddDevice,
    SeekDrag(f32),
    SeekRelease,
    SelectInput(PlaySource),
    // ---- multiroom ----
    TopologyTick,
    StatusRefreshed(String, Option<DeviceStatus>),
    Slaves(String, Vec<Slave>),
    NameGroups(String, Vec<NameGroup>),
    /// Send a command to a specific device (by IP), then refresh topology.
    SendTo(IpAddr, Command),
    GroupSent(&'static str, Result<(), String>),
    /// The topology has had time to settle after a group change.
    GroupSettled,
    /// Add a device (by id) to the selected device's group.
    /// Add a room (first id) to the group led by another (second id).
    AddToGroup(String, String),
    GroupVolumeDrag(IpAddr, u8),
    GroupVolumeRelease,
    MemberVolumeDrag(IpAddr, u8),
    MemberVolumeRelease,
    // ---- settings ----
    SetTab(Tab),
    Eq(crate::eq::EqMsg),
    Queue(crate::queue::QueueMsg),
    PresetEdit(crate::presets::PresetMsg),
    Alarm(crate::alarms::AlarmMsg),
    Library(crate::library::LibraryMsg),
    Bluetooth(crate::bluetooth::BtMsg),
    Inputs(String, Vec<PlaySource>),
    SettingsLoaded(String, crate::settings::SettingsData),
    /// Apply a setting on the selected device, then reload its settings.
    Setting(Command),
    /// Open or close a settings row's editor.
    SettingsDetail(crate::settings::Detail),
    SettingDone(String, Result<(), String>),
    RenameChanged(String),
    RenameSubmit,
    MaxVolumeDrag(u8),
    MaxVolumeRelease,
    AskConfirm(Confirm),
    ConfirmYes,
    ConfirmNo,
    // ---- theme, gallery, screenshots ----
    SystemTheme(iced::theme::Mode),
    Gallery(crate::gallery::Msg),
    Capture,
    Captured(iced::window::Screenshot),
}

impl App {
    pub fn boot(opts: Options) -> (Self, Task<Message>) {
        let env_tab = match std::env::var("WIIM_RS_TAB").as_deref() {
            Ok("settings") => Tab::Settings,
            Ok("eq" | "peq") => Tab::Eq,
            _ => Tab::NowPlaying,
        };
        let demo =
            opts.demo || (opts.screenshot && !opts.live && opts.screen != Some(Screen::Gallery));
        let mut app = Self {
            devices: Vec::new(),
            selected: None,
            discovering: true,
            manual_ip: String::new(),
            notice: None,
            volume_drag: None,
            seek_drag: None,
            art_cache: HashMap::new(),
            art_order: VecDeque::new(),
            group_volume_drag: None,
            member_volume_drag: None,
            poll_epoch: 0,
            poll_in_flight: None,
            settle_seq: 0,
            pointer_down: false,
            now: Instant::now(),
            group_busy: None,
            queue_editing: false,
            alarm_form: None,
            library: Default::default(),
            bt: Default::default(),
            topology_in_flight: 0,
            // `--screen` wins; `WIIM_RS_TAB=settings|eq|peq` still works.
            tab: match opts.screen {
                Some(Screen::Sound) => Tab::Eq,
                Some(Screen::Library) => Tab::Library,
                Some(Screen::Settings) => Tab::Settings,
                Some(Screen::NowPlaying) => Tab::NowPlaying,
                Some(Screen::Rooms) => Tab::Rooms,
                _ => env_tab,
            },
            rename_text: String::new(),
            max_volume_drag: None,
            settings_detail: None,
            confirm: None,
            eq_source: None,
            eq_prefer: (std::env::var("WIIM_RS_TAB").as_deref() == Ok("peq"))
                .then_some(wiim_proto::eq::EqPlugin::Parametric),
            eq_save_name: String::new(),
            eq_failed: false,
            presets_failed: false,
            alarms_failed: false,
            balance_drag: None,
            mode: opts.mode.unwrap_or_default(),
            mode_forced: opts.mode.is_some(),
            gallery: (opts.screen == Some(Screen::Gallery)).then(crate::gallery::State::default),
            screenshot: opts.screen.filter(|_| opts.screenshot),
            demo,
            adding_device: false,
            last_room: if demo {
                None
            } else {
                crate::prefs::last_room()
            },
            room_chosen: false,
            rooms_saved: Vec::new(),
            eq_graph: Default::default(),
            volume_seq: 0,
            http: Client::default_http(),
        };
        let mut tasks = Vec::new();
        if demo {
            app.devices = crate::demo::devices(app.http.clone());
            app.selected = app.devices.first().map(Device::id);
            app.discovering = false;
            // `WIIM_RS_TAB=peq` opens the sample rooms on the parametric editor too.
            if let Some(plugin) = app.eq_prefer {
                for e in app.devices.iter_mut().filter_map(|d| d.eq.as_mut()) {
                    e.plugin = plugin;
                }
            }
        } else {
            // The rooms from last time are listed at once and asked directly; the search
            // runs alongside and finds what is new or has moved.
            let remembered = crate::prefs::rooms();
            let known: Vec<IpAddr> = remembered.iter().map(|r| r.ip).collect();
            for room in remembered {
                let client = Client::with_endpoint(room.ip, app.http.clone(), room.endpoint);
                let mut d = Device::new(
                    Found {
                        ip: room.ip,
                        status: room.status,
                        description: None,
                        via: wiim_discovery::Via::Manual,
                        client: Some(client),
                    },
                    app.http.clone(),
                );
                d.confirmed = false;
                if !app.devices.iter().any(|o| o.id() == d.id()) {
                    app.devices.push(d);
                }
            }
            app.devices.sort_by_key(|d| d.name().to_lowercase());
            app.rooms_saved = app.rooms_key();
            let open = app
                .last_room
                .clone()
                .filter(|id| app.devices.iter().any(|d| &d.id() == id))
                .or_else(|| app.devices.first().map(Device::id));
            if let Some(id) = open {
                tasks.push(app.select(id));
            }
            tasks.push(discovery_task(app.http.clone(), known));
        }
        if !app.mode_forced {
            tasks.push(iced::system::theme().map(Message::SystemTheme));
        }
        if let Some(screen) = app.screenshot {
            // Give fonts, discovery and the first loads time to land before capturing.
            let wait = match screen {
                Screen::Gallery => Duration::from_millis(800),
                _ if app.demo => Duration::from_millis(800),
                _ => DISCOVERY_WINDOW + Duration::from_secs(2),
            };
            tasks.push(Task::perform(tokio::time::sleep(wait), |_| {
                Message::Capture
            }));
        }
        if app.tab == Tab::Library {
            tasks.push(app.library_open());
        }
        crate::timing::mark("app booted");
        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        match self.selected_device() {
            Some(d) => format!("wiim-rs — {}", d.name()),
            None => "wiim-rs".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        crate::theme::theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = Vec::new();
        if !self.mode_forced {
            subs.push(iced::system::theme_changes().map(Message::SystemTheme));
        }
        if !self.devices.is_empty() && !self.demo {
            subs.push(iced::time::every(Duration::from_millis(1000)).map(|_| Message::Tick));
            subs.push(iced::time::every(TOPOLOGY_INTERVAL).map(|_| Message::TopologyTick));
        }
        if self.gallery.is_none() {
            subs.push(iced::event::listen_with(input_event));
        }
        if self.notice.is_some() {
            subs.push(iced::time::every(Duration::from_millis(500)).map(|_| Message::NoticeTick));
        }
        if self
            .devices
            .iter()
            .any(|d| d.cover_fade.is_animating(self.now))
        {
            subs.push(iced::window::frames().map(Message::Frame));
        }
        Subscription::batch(subs)
    }

    /// Show a passing message ("Copied the EQ curve to the clipboard.").
    pub(crate) fn info(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            kind: NoticeKind::Info,
            shown: Instant::now(),
        });
    }

    /// Show a failure as "Couldn't <what>: <detail>." (`what` like "change the volume").
    pub(crate) fn fail(&mut self, what: &str, detail: impl std::fmt::Display) {
        self.notice = Some(Notice {
            text: format!("Couldn't {what}: {}.", brief(&detail.to_string())),
            kind: NoticeKind::Error,
            shown: Instant::now(),
        });
    }

    /// Show a failure that needs no detail ("That isn't an IP address.").
    pub(crate) fn problem(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            kind: NoticeKind::Error,
            shown: Instant::now(),
        });
    }

    /// Poll the selected room now, unless a poll for this epoch is already out.
    fn poll_now(&mut self) -> Task<Message> {
        if self.demo || self.poll_in_flight == Some(self.poll_epoch) {
            return Task::none();
        }
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let (id, client, epoch) = (d.id(), d.client.clone(), self.poll_epoch);
        self.poll_in_flight = Some(epoch);
        poll_task(id, client, epoch)
    }

    /// Something changed the room: drop any poll that is out and read the state again.
    pub(crate) fn refresh_player(&mut self) -> Task<Message> {
        self.poll_epoch += 1;
        self.poll_now()
    }

    /// A release-only slider changed: send it shortly unless a drag is under way (a drag
    /// sends on release). Arrow keys and Ctrl+wheel change a slider without a release.
    pub(crate) fn settle_later(&mut self, slider: Slider) -> Task<Message> {
        self.settle_seq += 1;
        let seq = self.settle_seq;
        Task::perform(tokio::time::sleep(SETTLE), move |_| {
            Message::Settle(slider, seq)
        })
    }

    /// A slider's release was handled: any pending settle is void.
    pub(crate) fn settled(&mut self) {
        self.settle_seq += 1;
    }

    /// Drop the open confirmation, form or editor, innermost first. Returns whether
    /// anything closed.
    fn cancel(&mut self) -> bool {
        if self.confirm.take().is_some() {
            return true;
        }
        if self.alarm_form.take().is_some() {
            return true;
        }
        if self.settings_detail.take().is_some() {
            self.rename_text.clear();
            return true;
        }
        if std::mem::take(&mut self.queue_editing) {
            return true;
        }
        std::mem::take(&mut self.adding_device)
    }

    /// Keyboard shortcuts (keys no widget used).
    fn on_key(&mut self, key: keyboard::Key, modifiers: keyboard::Modifiers) -> Task<Message> {
        use keyboard::key::Named;
        let command = modifiers.command();
        let live = self
            .selected_device()
            .is_some_and(|d| d.player.is_some() && !d.is_slave() && !d.is_offline());
        match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => {
                self.cancel();
                Task::none()
            }
            keyboard::Key::Named(Named::F5) => self.update(Message::Rescan),
            keyboard::Key::Named(Named::Space) if live && !command => {
                self.update(Message::TogglePlay)
            }
            keyboard::Key::Named(Named::ArrowRight) if live && command => {
                self.update(Message::Send(Command::Next))
            }
            keyboard::Key::Named(Named::ArrowLeft) if live && command => {
                self.update(Message::Send(Command::Previous))
            }
            keyboard::Key::Named(Named::ArrowUp) if !command => self.nudge_volume(VOLUME_STEP),
            keyboard::Key::Named(Named::ArrowDown) if !command => self.nudge_volume(-VOLUME_STEP),
            keyboard::Key::Character("m" | "M") if !command && !modifiers.alt() => {
                self.update(Message::ToggleMute)
            }
            keyboard::Key::Character(c) if command => {
                let tab = match c {
                    "1" => Tab::NowPlaying,
                    "2" => Tab::Library,
                    "3" => Tab::Eq,
                    "4" => Tab::Settings,
                    "g" | "G" => Tab::Rooms,
                    _ => return Task::none(),
                };
                self.update(Message::SetTab(tab))
            }
            _ => Task::none(),
        }
    }

    /// Move the selected room's volume by `by` through the usual debounce.
    fn nudge_volume(&mut self, by: i16) -> Task<Message> {
        let Some(p) = self.selected_device().and_then(|d| d.player.as_ref()) else {
            return Task::none();
        };
        let now = i16::from(self.volume_drag.unwrap_or(p.volume()));
        let v = (now + by).clamp(0, 100) as u8;
        self.update(Message::VolumeDrag(v))
    }

    /// Show a command's effect before the device confirms it.
    fn apply_locally(&mut self, cmd: &Command) {
        let now = Instant::now();
        let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id)) else {
            return;
        };
        match cmd {
            // The mode code of an input varies by model, so remember the choice instead.
            Command::Switch(src) => d.pending_input = Some((*src, INPUT_POLLS)),
            Command::SetSoundCardOutput(body) => {
                if let Some(s) = d.settings.as_mut()
                    && let Some(card) = s.sound_cards.iter().find(|c| c.switch_body() == *body)
                    && let Some(a) = s.active_output.as_mut()
                {
                    a.mode = card.mode.clone();
                }
            }
            Command::Seek(_) => {
                crate::demo::apply(d, cmd);
                d.polled_at = Some(now);
            }
            _ => crate::demo::apply(d, cmd),
        }
    }

    /// Keep a cover in memory, dropping the oldest beyond [`ART_CACHE`].
    fn cache_art(&mut self, url: String, handle: image::Handle) {
        if self.art_cache.insert(url.clone(), handle).is_none() {
            self.art_order.push_back(url);
        }
        while self.art_order.len() > ART_CACHE {
            if let Some(old) = self.art_order.pop_front() {
                self.art_cache.remove(&old);
            }
        }
    }

    pub fn selected_device(&self) -> Option<&Device> {
        let id = self.selected.as_ref()?;
        self.devices.iter().find(|d| &d.id() == id)
    }

    pub(crate) fn device_mut(&mut self, id: &str) -> Option<&mut Device> {
        self.devices.iter_mut().find(|d| d.id() == id)
    }

    /// The device leading `d`'s group, if `d` is a member and the leader is known.
    pub fn master_of(&self, d: &Device) -> Option<&Device> {
        if !d.is_slave() {
            return None;
        }
        let s = &d.found.status;
        self.devices.iter().find(|m| {
            (!s.master_uuid.is_empty() && m.uuid().eq_ignore_ascii_case(&s.master_uuid))
                || (!s.master_ip.is_empty() && m.found.ip.to_string() == s.master_ip)
        })
    }

    /// Devices that lead `master`'s group as members (by our topology view).
    pub fn members_of<'a>(&'a self, master: &'a Device) -> impl Iterator<Item = &'a Device> + 'a {
        self.devices
            .iter()
            .filter(move |d| self.master_of(d).is_some_and(|m| m.id() == master.id()))
    }

    fn refresh_group_details(&self, id: &str) -> Task<Message> {
        let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
            return Task::none();
        };
        if d.is_slave() {
            return Task::none();
        }
        let (c1, c2) = (d.client.clone(), d.client.clone());
        let (id1, id2) = (id.to_string(), id.to_string());
        Task::batch([
            Task::perform(
                async move {
                    c1.slave_list()
                        .await
                        .map(|l| l.slave_list)
                        .unwrap_or_default()
                },
                move |l| Message::Slaves(id1.clone(), l),
            ),
            Task::perform(
                async move {
                    c2.name_groups()
                        .await
                        .map(|g| g.grouplist)
                        .unwrap_or_default()
                },
                move |g| Message::NameGroups(id2.clone(), g),
            ),
        ])
    }

    fn send_to(&mut self, ip: IpAddr, cmd: Command) -> Task<Message> {
        if self.demo {
            crate::demo::apply_to(&mut self.devices, ip, &cmd);
            return Task::none();
        }
        let client = Client::with_http(ip, self.http.clone());
        let what = describe(&cmd);
        Task::perform(
            async move { client.exec(&cmd).await.map_err(|e| e.to_string()) },
            move |r| Message::GroupSent(what, r),
        )
    }

    /// What identifies the remembered rooms; the file is rewritten when it changes.
    fn rooms_key(&self) -> Vec<(String, IpAddr, String)> {
        self.devices
            .iter()
            .map(|d| (d.id(), d.found.ip, d.name().to_string()))
            .collect()
    }

    /// Remember the rooms for the next start, if they changed.
    fn save_rooms(&mut self) {
        let key = self.rooms_key();
        if self.demo || key == self.rooms_saved {
            return;
        }
        self.rooms_saved = key;
        let rooms: Vec<crate::prefs::Room> = self
            .devices
            .iter()
            .map(|d| crate::prefs::Room {
                ip: d.found.ip,
                endpoint: d.client.endpoint(),
                status: d.found.status.clone(),
            })
            .collect();
        crate::prefs::set_rooms(&rooms);
    }

    fn add_device(&mut self, found: Found) -> Task<Message> {
        let id = found.id();
        let http = self.http.clone();
        let is_selected = self.selected.as_deref() == Some(id.as_str());
        if let Some(existing) = self.device_mut(&id) {
            // A room we knew: it may have moved to another address since.
            let moved = existing.found.ip != found.ip;
            if moved {
                existing.client = found
                    .client
                    .clone()
                    .unwrap_or_else(|| Client::with_http(found.ip, http));
                existing.renderer = None;
            }
            existing.confirmed = true;
            existing.found = found;
            self.save_rooms();
            return if moved && is_selected {
                self.select(id)
            } else {
                Task::none()
            };
        }
        self.devices.push(Device::new(found, http));
        self.devices.sort_by_key(|d| d.name().to_lowercase());
        self.save_rooms();
        // Open the room from last time when it turns up, unless the user has already
        // picked one; until then, the first room found.
        let remembered = self.last_room.as_deref() == Some(id.as_str());
        if self.selected.is_none() || (remembered && !self.room_chosen) {
            return self.select(id);
        }
        // Another room: read its state now rather than at the next round, so the
        // sidebar is right and switching to it shows it at once.
        match self.devices.iter().find(|d| d.id() == id) {
            Some(d) if !self.demo => {
                let client = d.client.clone();
                Task::perform(async move { client.player_status().await.ok() }, move |p| {
                    Message::BackgroundPolled(id.clone(), p)
                })
            }
            _ => Task::none(),
        }
    }

    /// The room's state is on screen: now read what its other tabs show, so Settings and
    /// Sound open with their data already there. These reads queue behind the poll on the
    /// room's one connection, so they never hold it up.
    fn prefetch(&mut self, id: &str) -> Task<Message> {
        let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
            return Task::none();
        };
        let settings = match d.settings {
            None => load_settings_task(d.id(), d.client.clone()),
            Some(_) => Task::none(),
        };
        let eq = if d.eq.is_none() && d.caps.supports(wiim_proto::SettingType::Eq) {
            self.eq_open()
        } else {
            Task::none()
        };
        Task::batch([settings, eq])
    }

    /// The search is over: rooms remembered from last time that never answered are gone.
    fn drop_unconfirmed(&mut self) -> Task<Message> {
        let before = self.devices.len();
        self.devices.retain(|d| d.confirmed);
        if self.devices.len() == before {
            return Task::none();
        }
        self.save_rooms();
        let open = self.selected.clone();
        if open.is_some_and(|id| self.devices.iter().any(|d| d.id() == id)) {
            return Task::none();
        }
        self.selected = None;
        match self.devices.first().map(Device::id) {
            Some(id) => self.select(id),
            None => Task::none(),
        }
    }

    /// Read the presets the keys play (httpapi `getPresetInfo`) again, after `delay`.
    pub(crate) fn reload_preset_keys(&self, id: &str, delay: Duration) -> Task<Message> {
        let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
            return Task::none();
        };
        let (client, id) = (d.client.clone(), id.to_string());
        Task::perform(
            async move {
                tokio::time::sleep(delay).await;
                client.presets().await.map(|p| p.preset_list).ok()
            },
            move |p| match p {
                Some(p) => Message::Presets(id.clone(), p),
                None => Message::Noop,
            },
        )
    }

    fn select(&mut self, id: String) -> Task<Message> {
        self.bt = Default::default();
        self.alarm_form = None;
        self.eq_failed = false;
        self.presets_failed = false;
        self.alarms_failed = false;
        self.selected = Some(id.clone());
        self.eq_graph.clear();
        self.volume_drag = None;
        self.rename_text.clear();
        self.max_volume_drag = None;
        self.settings_detail = None;
        self.confirm = None;
        self.seek_drag = None;
        self.eq_save_name.clear();
        self.balance_drag = None;
        self.settled();
        // Answers still on their way belong to the room we left.
        self.poll_epoch += 1;
        let Some(d) = self.device_mut(&id) else {
            return Task::none();
        };
        let client = d.client.clone();
        let presets = Task::perform(
            {
                let client = client.clone();
                async move {
                    client
                        .presets()
                        .await
                        .map(|p| p.preset_list)
                        .unwrap_or_default()
                }
            },
            {
                let id = id.clone();
                move |p| Message::Presets(id.clone(), p)
            },
        );
        let details = self.refresh_group_details(&id);
        let inputs = {
            let (id, client) = (id.clone(), client.clone());
            Task::perform(
                async move {
                    client
                        .audio_inputs()
                        .await
                        .map(|i| i.sources())
                        .unwrap_or_default()
                },
                move |i| Message::Inputs(id.clone(), i),
            )
        };
        let settings = if self.tab == Tab::Settings {
            load_settings_task(id.clone(), client.clone())
        } else {
            Task::none()
        };
        let eq = if self.tab == Tab::Eq {
            self.eq_open()
        } else {
            Task::none()
        };
        let sleep = {
            let (id, client) = (id.clone(), client.clone());
            Task::perform(async move { client.sleep_timer().await.ok() }, move |s| {
                Message::SleepLoaded(id.clone(), s)
            })
        };
        if self.demo {
            return Task::none();
        }
        self.queue_editing = false;
        Task::batch([
            self.poll_now(),
            self.load_queue(&id, Duration::ZERO),
            presets,
            details,
            inputs,
            settings,
            eq,
            sleep,
        ])
    }

    fn send(&mut self, cmd: Command) -> Task<Message> {
        if self.demo {
            if let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id)) {
                crate::demo::apply(d, &cmd);
            }
            return Task::none();
        }
        // Show the change at once. Polls already out may still report the old state, so
        // start a new epoch: their answers are dropped.
        self.apply_locally(&cmd);
        self.poll_epoch += 1;
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let client = d.client.clone();
        let what = describe(&cmd);
        Task::perform(
            async move { client.exec(&cmd).await.map_err(|e| e.to_string()) },
            move |r| Message::Sent(what, r),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SystemTheme(mode) => {
                if !self.mode_forced {
                    self.mode = mode.into();
                    self.eq_graph.clear();
                }
                Task::none()
            }
            Message::Gallery(msg) => {
                if let Some(g) = &mut self.gallery {
                    g.update(msg);
                }
                Task::none()
            }
            Message::Capture => iced::window::latest()
                .and_then(iced::window::screenshot)
                .map(Message::Captured),
            Message::Captured(shot) => {
                let name = self.screenshot.map_or("screen", Screen::name);
                match save_screenshot(name, self.mode, &shot) {
                    Ok(path) => println!("saved {}", path.display()),
                    Err(e) => eprintln!("screenshot failed: {e}"),
                }
                iced::exit()
            }
            Message::Discovered(found) => {
                crate::timing::mark("first room found");
                self.add_device(found)
            }
            Message::DiscoveryFinished => {
                crate::timing::mark("discovery finished");
                self.discovering = false;
                let task = self.drop_unconfirmed();
                if self.devices.is_empty() {
                    self.problem(
                        "No rooms found. Check that this computer is on the same network, or add a device by IP.",
                    );
                }
                task
            }
            Message::Rescan => {
                if self.discovering {
                    return Task::none();
                }
                self.discovering = true;
                self.notice = None;
                let known = self.devices.iter().map(|d| d.found.ip).collect();
                discovery_task(self.http.clone(), known)
            }
            Message::ManualIpChanged(s) => {
                self.manual_ip = s;
                Task::none()
            }
            Message::AddManual => {
                let text = self.manual_ip.trim().to_string();
                let Ok(ip) = text.parse::<IpAddr>() else {
                    self.problem(format!("“{text}” isn't an IP address."));
                    return Task::none();
                };
                self.info(format!("Connecting to {ip}…"));
                let http = self.http.clone();
                Task::perform(wiim_discovery::probe(ip, http), move |f| {
                    Message::ManualResult(text.clone(), f)
                })
            }
            Message::ManualResult(text, found) => match found {
                Some(f) => {
                    self.manual_ip.clear();
                    self.notice = None;
                    self.adding_device = false;
                    let id = f.id();
                    let t = self.add_device(f);
                    Task::batch([t, self.select(id)])
                }
                None => {
                    self.problem(format!("No WiiM device answered at {text}."));
                    Task::none()
                }
            },
            Message::Select(id) => {
                // Choosing a room leaves the (home-wide) Group rooms page.
                if self.tab == Tab::Rooms {
                    self.tab = Tab::NowPlaying;
                }
                self.room_chosen = true;
                if !self.demo {
                    crate::prefs::set_last_room(&id);
                }
                self.select(id)
            }
            Message::Tick => {
                self.now = Instant::now();
                self.poll_now()
            }
            Message::Noop => Task::none(),
            Message::Frame(now) => {
                self.now = now;
                Task::none()
            }
            Message::NoticeTick => {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.expired(Instant::now()))
                {
                    self.notice = None;
                }
                Task::none()
            }
            Message::DismissNotice => {
                self.notice = None;
                Task::none()
            }
            Message::Pointer(down) => {
                self.pointer_down = down;
                // The dial has no release event: letting go ends its drag.
                if !down && self.volume_drag.is_some() {
                    return self.update(Message::VolumeRelease);
                }
                Task::none()
            }
            Message::Key(key, modifiers) => self.on_key(key, modifiers),
            Message::Settle(slider, seq) => {
                if seq != self.settle_seq || self.pointer_down {
                    return Task::none();
                }
                use crate::eq::EqMsg;
                self.update(match slider {
                    Slider::Seek => Message::SeekRelease,
                    Slider::GroupVolume => Message::GroupVolumeRelease,
                    Slider::MemberVolume => Message::MemberVolumeRelease,
                    Slider::MaxVolume => Message::MaxVolumeRelease,
                    Slider::Balance => Message::Eq(EqMsg::BalanceRelease),
                    Slider::Graphic(i) => Message::Eq(EqMsg::GraphicRelease(i)),
                    Slider::Peq(i) => Message::Eq(EqMsg::PeqRelease(i)),
                })
            }
            Message::Polled(id, epoch, result) => {
                if epoch != self.poll_epoch {
                    // Read before the last command (or for the room we left): out of date.
                    return Task::none();
                }
                self.poll_in_flight = None;
                if result.is_ok() {
                    crate::timing::mark("first poll answered");
                }
                let now = Instant::now();
                self.now = now;
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                match result {
                    Ok(p) => {
                        let first = d.polled_at.is_none();
                        d.answered();
                        d.polled_at = Some(now);
                        d.pending_input = match d.pending_input {
                            Some((s, _)) if input_of(&p) == s => None,
                            Some((s, n)) if n > 1 => Some((s, n - 1)),
                            _ => None,
                        };
                        let key = track_key(&p);
                        let need_meta = key != d.meta_key;
                        d.player = Some(p);
                        let mut tasks = Vec::new();
                        if need_meta {
                            d.meta_key = key.clone();
                            let (client, for_id) = (d.client.clone(), id.clone());
                            // A new track moves the queue on, so read it again.
                            tasks.push(Task::perform(
                                async move { client.meta_info().await.ok().map(|m| m.meta) },
                                move |m| Message::Meta(for_id.clone(), key.clone(), m),
                            ));
                            tasks.push(self.load_queue(&id, Duration::ZERO));
                        }
                        if first {
                            tasks.push(self.prefetch(&id));
                        }
                        return Task::batch(tasks);
                    }
                    Err(e) => d.missed(e),
                }
                Task::none()
            }
            Message::Meta(id, key, meta) => {
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                if d.meta_key != key {
                    return Task::none(); // stale
                }
                d.art_url = meta.as_ref().and_then(|m| m.art_url()).map(str::to_string);
                d.meta = meta;
                let url = d.art_url.clone();
                let now = Instant::now();
                self.now = now;
                let cached = url.as_ref().and_then(|u| self.art_cache.get(u)).cloned();
                match (url, cached) {
                    // The cover on screen stays until the new one has loaded.
                    (Some(url), None) => {
                        let http = self.http.clone();
                        Task::perform(fetch_art(http, url.clone()), move |b| {
                            Message::ArtLoaded(url.clone(), b)
                        })
                    }
                    (url, cached) => {
                        if let Some(d) = self.device_mut(&id) {
                            d.set_cover(url.zip(cached), now);
                        }
                        Task::none()
                    }
                }
            }
            Message::ArtLoaded(url, handle) => {
                if let Some(h) = &handle {
                    self.cache_art(url.clone(), h.clone());
                }
                let now = Instant::now();
                self.now = now;
                for d in &mut self.devices {
                    if d.art_url.as_deref() == Some(url.as_str()) {
                        d.set_cover(handle.clone().map(|h| (url.clone(), h)), now);
                    }
                }
                Task::none()
            }
            Message::Presets(id, presets) => {
                if let Some(d) = self.device_mut(&id) {
                    d.presets = presets;
                }
                Task::none()
            }
            Message::Send(cmd) => self.send(cmd),
            Message::Sent(what, r) => {
                if let Err(e) = r {
                    self.fail(what, e);
                }
                // Read the state the command left (or, if it failed, the truth).
                self.refresh_player()
            }
            Message::TogglePlay => {
                let playing = self
                    .selected_device()
                    .and_then(|d| d.player.as_ref())
                    .is_some_and(|p| p.state() == wiim_proto::PlaybackState::Playing);
                self.send(if playing {
                    Command::Pause
                } else {
                    Command::Resume
                })
            }
            Message::ToggleMute => {
                let muted = self
                    .selected_device()
                    .and_then(|d| d.player.as_ref())
                    .is_some_and(|p| p.is_muted());
                self.send(Command::Mute(!muted))
            }
            Message::ToggleShuffle | Message::CycleRepeat => {
                let Some(p) = self.selected_device().and_then(|d| d.player.as_ref()) else {
                    return Task::none();
                };
                let mode = LoopMode::from_code(p.loop_mode.unwrap_or(4));
                let next = if matches!(message, Message::ToggleShuffle) {
                    mode.toggled_shuffle()
                } else {
                    mode.cycled_repeat()
                };
                self.send(Command::Loop(next))
            }
            Message::VolumeDrag(v) => {
                self.volume_drag = Some(v);
                self.volume_seq += 1;
                let seq = self.volume_seq;
                // Debounce: send shortly after the last movement while dragging.
                Task::perform(tokio::time::sleep(VOLUME_DEBOUNCE), move |_| {
                    Message::VolumeCommit(seq)
                })
            }
            Message::VolumeWheel(notches) => {
                let by = (notches * f32::from(VOLUME_STEP)).round() as i16;
                if by == 0 {
                    return Task::none();
                }
                self.nudge_volume(by)
            }
            Message::VolumeCommit(seq) => match self.volume_drag {
                Some(v) if seq == self.volume_seq => {
                    // While the button is down the drag value stays, so a poll can't move
                    // the handle under the pointer. Keys and the wheel have no release, so
                    // without a drag the value is handed over to the player state here.
                    if !self.pointer_down {
                        self.volume_drag = None;
                    }
                    self.send(Command::Volume(v))
                }
                _ => Task::none(),
            },
            Message::BackgroundPolled(id, player) => {
                if let Some(d) = self.device_mut(&id) {
                    match player {
                        Some(p) => {
                            d.answered();
                            d.player = Some(p);
                        }
                        None => d.missed("no answer".into()),
                    }
                }
                Task::none()
            }
            Message::SleepLoaded(id, secs) => {
                if let Some(d) = self.device_mut(&id) {
                    d.sleep = secs;
                }
                Task::none()
            }
            Message::CycleSleep => {
                const STEPS: [u32; 6] = [0, 15, 30, 45, 60, 90];
                let Some(d) = self.selected_device() else {
                    return Task::none();
                };
                let mins = d.sleep.unwrap_or(0).div_ceil(60);
                let next = STEPS.into_iter().find(|&m| m > mins).unwrap_or(0) * 60;
                let id = d.id();
                if let Some(d) = self.device_mut(&id) {
                    d.sleep = Some(next);
                }
                self.send(Command::SetShutdown(next))
            }
            Message::ToggleAddDevice => {
                self.adding_device = !self.adding_device;
                Task::none()
            }
            Message::VolumeRelease => {
                self.volume_seq += 1;
                let Some(v) = self.volume_drag.take() else {
                    return Task::none();
                };
                self.send(Command::Volume(v))
            }
            Message::SeekDrag(s) => {
                self.seek_drag = Some(s);
                self.settle_later(Slider::Seek)
            }
            Message::SeekRelease => {
                self.settled();
                let Some(s) = self.seek_drag.take() else {
                    return Task::none();
                };
                self.send(Command::Seek(s as u32))
            }
            Message::SelectInput(src) => self.send(Command::Switch(src)),
            Message::SetTab(tab) => {
                self.tab = tab;
                self.confirm = None;
                match (tab, self.selected_device()) {
                    (Tab::Settings, Some(d)) if !self.demo => {
                        load_settings_task(d.id(), d.client.clone())
                    }
                    (Tab::Eq, Some(_)) => self.eq_open(),
                    (Tab::Library, _) => self.library_open(),
                    _ => Task::none(),
                }
            }
            Message::Eq(m) => self.update_eq(m),
            Message::Queue(m) => self.update_queue(m),
            Message::PresetEdit(m) => self.update_presets(m),
            Message::Alarm(m) => self.update_alarms(m),
            Message::Library(m) => self.update_library(m),
            Message::Bluetooth(m) => self.update_bluetooth(m),
            Message::Inputs(id, inputs) => {
                if let Some(d) = self.device_mut(&id) {
                    d.inputs = inputs;
                }
                Task::none()
            }
            Message::SettingsLoaded(id, data) => {
                crate::timing::mark("settings loaded");
                if let Some(d) = self.device_mut(&id) {
                    d.settings = Some(data);
                }
                Task::none()
            }
            Message::SettingsDetail(detail) => {
                self.settings_detail = (self.settings_detail != Some(detail)).then_some(detail);
                self.rename_text.clear();
                self.confirm = None;
                self.alarm_form = None;
                match (self.settings_detail, self.selected.clone()) {
                    (Some(crate::settings::Detail::Presets), Some(id)) => {
                        self.load_presets(&id, Duration::ZERO)
                    }
                    (Some(crate::settings::Detail::Alarms), Some(id)) => {
                        self.load_alarms(&id, Duration::ZERO)
                    }
                    _ => Task::none(),
                }
            }
            Message::Setting(cmd) => {
                if self.demo {
                    if let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id)) {
                        crate::demo::apply(d, &cmd);
                    }
                    return Task::none();
                }
                // Every setting shows the change at once; the reload confirms it.
                self.apply_locally(&cmd);
                let Some(d) = self.selected_device() else {
                    return Task::none();
                };
                let (id, client) = (d.id(), d.client.clone());
                Task::perform(
                    async move { client.exec(&cmd).await.map_err(|e| e.to_string()) },
                    move |r| Message::SettingDone(id.clone(), r),
                )
            }
            Message::SettingDone(id, result) => {
                if let Err(e) = result {
                    self.fail("change that setting", e);
                }
                let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
                    return Task::none();
                };
                let client = d.client.clone();
                let status = {
                    let (id, client) = (id.clone(), client.clone());
                    Task::perform(async move { client.status().await.ok() }, move |s| {
                        Message::StatusRefreshed(id.clone(), s)
                    })
                };
                self.topology_in_flight += 1;
                Task::batch([load_settings_task(id, client), status])
            }
            Message::RenameChanged(s) => {
                self.rename_text = s;
                Task::none()
            }
            Message::RenameSubmit => {
                let name = self.rename_text.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                self.rename_text.clear();
                self.settings_detail = None;
                if let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id)) {
                    d.found.status.device_name = name.clone();
                }
                Task::done(Message::Setting(Command::SetDeviceName(name)))
            }
            Message::MaxVolumeDrag(v) => {
                self.max_volume_drag = Some(v);
                self.settle_later(Slider::MaxVolume)
            }
            Message::MaxVolumeRelease => {
                self.settled();
                let Some(v) = self.max_volume_drag.take() else {
                    return Task::none();
                };
                if let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id)) {
                    d.found.status.max_volume = Some(v as i64);
                }
                Task::done(Message::Setting(Command::SetMaxVolume(v)))
            }
            Message::AskConfirm(c) => {
                self.confirm = Some(c);
                Task::none()
            }
            Message::ConfirmNo => {
                self.confirm = None;
                Task::none()
            }
            Message::ConfirmYes => {
                let Some(c) = self.confirm.take() else {
                    return Task::none();
                };
                let name = self
                    .selected_device()
                    .map(|d| d.name().to_string())
                    .unwrap_or_default();
                use crate::{alarms::AlarmMsg, bluetooth::BtMsg, eq::EqMsg, presets::PresetMsg};
                match c {
                    Confirm::Restart => {
                        self.info(format!("{name} is restarting…"));
                        self.send(Command::Reboot)
                    }
                    Confirm::FactoryReset => {
                        self.info(format!(
                            "{name} is resetting to factory defaults. Set it up again with the WiiM Home app."
                        ));
                        self.send(Command::RestoreToDefault)
                    }
                    Confirm::ClearPreset(n) => {
                        self.update(Message::PresetEdit(PresetMsg::Clear(n)))
                    }
                    Confirm::DeleteAlarm(a) => self.update(Message::Alarm(AlarmMsg::Delete(a))),
                    Confirm::DeleteEqPreset => self.update(Message::Eq(EqMsg::Delete)),
                    Confirm::ForgetBluetooth(a) => {
                        self.update(Message::Bluetooth(BtMsg::Forget(a)))
                    }
                }
            }
            Message::TopologyTick => {
                if self.topology_in_flight > 0 {
                    return Task::none();
                }
                self.topology_in_flight = self.devices.len();
                let refresh = self.devices.iter().map(|d| {
                    let (id, client) = (d.id(), d.client.clone());
                    Task::perform(async move { client.status().await.ok() }, move |s| {
                        Message::StatusRefreshed(id.clone(), s)
                    })
                });
                // Group rooms shows every group; elsewhere only the selected room's.
                let details = if self.tab == Tab::Rooms {
                    Task::batch(
                        self.devices
                            .iter()
                            .map(|d| self.refresh_group_details(&d.id()))
                            .collect::<Vec<_>>(),
                    )
                } else {
                    self.selected
                        .clone()
                        .map(|id| self.refresh_group_details(&id))
                        .unwrap_or_else(Task::none)
                };
                // The sidebar shows playing/standby for every room.
                let players: Vec<_> = self
                    .devices
                    .iter()
                    .filter(|d| self.selected.as_deref() != Some(d.id().as_str()))
                    .map(|d| {
                        let (id, client) = (d.id(), d.client.clone());
                        Task::perform(async move { client.player_status().await.ok() }, move |p| {
                            Message::BackgroundPolled(id.clone(), p)
                        })
                    })
                    .collect();
                Task::batch(refresh.chain([details]).chain(players))
            }
            Message::StatusRefreshed(id, status) => {
                self.topology_in_flight = self.topology_in_flight.saturating_sub(1);
                if let (Some(d), Some(s)) = (self.device_mut(&id), status) {
                    d.found.status = s;
                }
                Task::none()
            }
            Message::Slaves(id, slaves) => {
                if let Some(d) = self.device_mut(&id) {
                    d.slaves = slaves;
                }
                Task::none()
            }
            Message::NameGroups(id, groups) => {
                if let Some(d) = self.device_mut(&id) {
                    d.name_groups = groups;
                }
                Task::none()
            }
            Message::SendTo(ip, cmd) => {
                // Group changes take a moment: their button says so until it has settled.
                let busy = match &cmd {
                    Command::Ungroup => Some(GroupBusy::Ungroup(ip)),
                    Command::SlaveKickout(member) => Some(GroupBusy::Remove(*member)),
                    Command::SetCurrentNameGroup(id) => Some(GroupBusy::Saved(id.clone())),
                    _ => None,
                };
                if busy.is_some() && !self.demo {
                    self.group_busy = busy;
                }
                self.send_to(ip, cmd)
            }
            Message::GroupSent(what, r) => {
                if let Err(e) = r {
                    self.fail(what, e);
                    self.group_busy = None;
                }
                // Firmware needs a moment to settle group changes; refresh now and again shortly.
                self.topology_in_flight = 0;
                Task::batch([
                    Task::done(Message::TopologyTick),
                    Task::perform(tokio::time::sleep(GROUP_SETTLE), |_| Message::GroupSettled),
                ])
            }
            Message::GroupSettled => {
                self.group_busy = None;
                self.topology_in_flight = 0;
                self.update(Message::TopologyTick)
            }
            Message::AddToGroup(member_id, leader_id) => {
                let ip_of = |id: &str| {
                    self.devices
                        .iter()
                        .find(|d| d.id() == id)
                        .map(|d| d.found.ip)
                };
                let (Some(member), Some(leader)) = (ip_of(&member_id), ip_of(&leader_id)) else {
                    return Task::none();
                };
                if !self.demo {
                    self.group_busy = Some(GroupBusy::Join(member));
                }
                self.send_to(member, Command::JoinGroup(leader))
            }
            Message::GroupVolumeDrag(ip, v) => {
                self.group_volume_drag = Some((ip, v));
                self.settle_later(Slider::GroupVolume)
            }
            Message::GroupVolumeRelease => {
                self.settled();
                let Some((leader, v)) = self.group_volume_drag.take() else {
                    return Task::none();
                };
                // `slave_vol` only changed the leader on real hardware, so set the leader and
                // then each member to the same value.
                let members: Vec<IpAddr> = self
                    .devices
                    .iter()
                    .find(|d| d.found.ip == leader)
                    .map(|d| d.slaves.iter().filter_map(|s| s.ip_addr()).collect())
                    .unwrap_or_default();
                let mut tasks = vec![self.send_to(leader, Command::Volume(v))];
                for m in members {
                    tasks.push(self.send_to(leader, Command::SlaveVolume(m, v)));
                }
                // Show the new volumes until the next refresh confirms them.
                if let Some(d) = self.devices.iter_mut().find(|d| d.found.ip == leader) {
                    if let Some(p) = d.player.as_mut() {
                        p.vol = Some(v as i64);
                    }
                    for s in &mut d.slaves {
                        s.volume = Some(v as i64);
                    }
                }
                Task::batch(tasks)
            }
            Message::MemberVolumeDrag(ip, v) => {
                self.member_volume_drag = Some((ip, v));
                self.settle_later(Slider::MemberVolume)
            }
            Message::MemberVolumeRelease => {
                self.settled();
                let Some((ip, v)) = self.member_volume_drag.take() else {
                    return Task::none();
                };
                // A leader sets its own volume; a member's goes through its leader.
                if let Some(d) = self
                    .devices
                    .iter_mut()
                    .find(|d| d.found.ip == ip && !d.is_slave())
                {
                    if let Some(p) = d.player.as_mut() {
                        p.vol = Some(v as i64);
                    }
                    return self.send_to(ip, Command::Volume(v));
                }
                let Some(leader) = self.devices.iter_mut().find_map(|d| {
                    let leader_ip = d.found.ip;
                    d.slaves
                        .iter_mut()
                        .find(|s| s.ip_addr() == Some(ip))
                        .map(|s| {
                            s.volume = Some(v as i64);
                            leader_ip
                        })
                }) else {
                    return Task::none();
                };
                self.send_to(leader, Command::SlaveVolume(ip, v))
            }
        }
    }
}

/// Write a window capture to `target/screens/<name>[-dark].png`.
fn save_screenshot(
    name: &str,
    mode: crate::theme::Mode,
    shot: &iced::window::Screenshot,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.parent().unwrap_or(root).join("target").join("screens");
    std::fs::create_dir_all(&dir)?;
    let suffix = if mode == crate::theme::Mode::Dark {
        "-dark"
    } else {
        ""
    };
    let path = dir.join(format!("{name}{suffix}.png"));
    let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
    let mut enc = png::Encoder::new(file, shot.size.width, shot.size.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&shot.rgba)?;
    Ok(path)
}

/// Search the network, asking the `known` addresses directly at the same time.
fn discovery_task(http: reqwest::Client, known: Vec<IpAddr>) -> Task<Message> {
    // `discover` must run inside the Tokio runtime, so start it from within the stream.
    let s = stream::once(async move { wiim_discovery::discover(DISCOVERY_WINDOW, http, known) })
        .flat_map(|rx| {
            stream::unfold(rx, |mut rx| async move {
                rx.recv().await.map(|f| (Message::Discovered(f), rx))
            })
        });
    Task::stream(s.chain(stream::once(async { Message::DiscoveryFinished })))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    NowPlaying,
    Library,
    Eq,
    Settings,
    /// "Group rooms" in the sidebar (not in the tab bar).
    Rooms,
}

/// A destructive action waiting for "yes": only what the app can't undo asks first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    Restart,
    FactoryReset,
    /// Clear preset N.
    ClearPreset(u32),
    /// Delete the alarm with this name.
    DeleteAlarm(String),
    /// Delete the selected custom EQ preset.
    DeleteEqPreset,
    /// Forget the paired Bluetooth device with this address.
    ForgetBluetooth(String),
}

/// What the window tells the app: left button presses (a slider may be mid-drag) and key
/// presses no widget used.
fn input_event(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            Some(Message::Pointer(true))
        }
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::Pointer(false))
        }
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
            if status == iced::event::Status::Ignored =>
        {
            Some(Message::Key(key, modifiers))
        }
        _ => None,
    }
}

pub(crate) fn load_settings_task(id: String, client: Client) -> Task<Message> {
    Task::perform(crate::settings::load(client), move |d| {
        Message::SettingsLoaded(id.clone(), d)
    })
}

fn poll_task(id: String, client: Client, epoch: u64) -> Task<Message> {
    Task::perform(
        async move { client.player_status().await.map_err(|e| e.to_string()) },
        move |r| Message::Polled(id.clone(), epoch, r),
    )
}

/// Fetch a cover and get it ready to draw: decoded and scaled down on a worker thread, so
/// the frame that first shows it doesn't stall on a large JPEG.
async fn fetch_art(http: reqwest::Client, url: String) -> Option<image::Handle> {
    let resp = http.get(&url).send().await.ok()?.error_for_status().ok()?;
    let bytes = resp.bytes().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let art = ::image::load_from_memory(&bytes).ok()?;
        // Twice the largest cover, for high-density screens.
        let max = (crate::theme::tokens::dim::COVER_LARGE * 2.0) as u32;
        let art = if art.width() > max || art.height() > max {
            art.resize(max, max, ::image::imageops::FilterType::Triangle)
        } else {
            art
        };
        let rgba = art.into_rgba8();
        let (width, height) = rgba.dimensions();
        Some(image::Handle::from_rgba(width, height, rgba.into_raw()))
    })
    .await
    .ok()?
}

use iced::futures::StreamExt as _;

#[cfg(test)]
mod tests {
    use super::*;

    /// The demo rooms, with commands taking the real (optimistic) path. Tasks are built
    /// but never run, so nothing touches the network.
    fn app() -> App {
        let (mut app, _) = App::boot(Options {
            demo: true,
            ..Options::default()
        });
        app.demo = false;
        app
    }

    fn selected(app: &App) -> &Device {
        app.selected_device().expect("a demo room is selected")
    }

    #[test]
    fn commands_show_at_once_and_stale_polls_are_dropped() {
        let mut app = app();
        let id = selected(&app).id();
        let before = selected(&app).player.clone().expect("demo player");
        let epoch = app.poll_epoch;
        let was_playing = selected(&app).is_playing();
        let was_muted = before.is_muted();

        let _ = app.update(Message::TogglePlay);
        let _ = app.update(Message::ToggleMute);
        assert_ne!(selected(&app).is_playing(), was_playing);
        assert_ne!(
            selected(&app).player.as_ref().unwrap().is_muted(),
            was_muted
        );

        // A poll that left before the commands reports the old state: ignored.
        let _ = app.update(Message::Polled(id.clone(), epoch, Ok(before.clone())));
        assert_ne!(selected(&app).is_playing(), was_playing);

        // A current poll is the truth.
        let _ = app.update(Message::Polled(id, app.poll_epoch, Ok(before)));
        assert_eq!(selected(&app).is_playing(), was_playing);
    }

    #[test]
    fn a_room_is_offline_after_two_missed_polls_and_back_after_one_answer() {
        let mut app = app();
        let id = selected(&app).id();
        let player = selected(&app).player.clone();
        let _ = app.update(Message::BackgroundPolled(id.clone(), None));
        assert!(!selected(&app).is_offline());
        let _ = app.update(Message::BackgroundPolled(id.clone(), None));
        assert!(selected(&app).is_offline());
        let _ = app.update(Message::BackgroundPolled(id, player));
        assert!(!selected(&app).is_offline());
    }

    #[test]
    fn notices_expire_errors_later_than_info() {
        let mut app = app();
        app.info("Saved.");
        let info = app.notice.clone().unwrap();
        app.fail("save the preset", "HTTP 500");
        let error = app.notice.clone().unwrap();
        assert_eq!(error.kind, NoticeKind::Error);
        assert!(error.text.starts_with("Couldn't save the preset"));

        let later = |d: Duration| Instant::now() + d;
        assert!(!info.expired(later(NOTICE_INFO / 2)));
        assert!(info.expired(later(NOTICE_INFO + Duration::from_secs(1))));
        assert!(!error.expired(later(NOTICE_INFO + Duration::from_secs(1))));
        assert!(error.expired(later(NOTICE_ERROR + Duration::from_secs(1))));
    }

    #[test]
    fn a_slider_settles_only_when_idle_and_the_button_is_up() {
        // The settle timer is created inside the runtime, as in the running app.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime");
        let _guard = runtime.enter();
        let mut app = app();
        let _ = app.update(Message::Pointer(true));
        let _ = app.update(Message::SeekDrag(30.0));
        let seq = app.settle_seq;

        // Still dragging: the timer does nothing.
        let _ = app.update(Message::Settle(Slider::Seek, seq));
        assert_eq!(app.seek_drag, Some(30.0));

        // Moved again since the timer started: that timer is out of date.
        let _ = app.update(Message::Pointer(false));
        let _ = app.update(Message::SeekDrag(40.0));
        let _ = app.update(Message::Settle(Slider::Seek, seq));
        assert_eq!(app.seek_drag, Some(40.0));

        // Keyboard or wheel change with no release: the timer sends it.
        let _ = app.update(Message::Settle(Slider::Seek, app.settle_seq));
        assert_eq!(app.seek_drag, None);
    }

    fn found(n: u8, name: &str) -> Found {
        let mut f = selected(&app()).found.clone();
        f.ip = std::net::IpAddr::from([192, 0, 2, n]);
        f.status.uuid = format!("uuid-{n}");
        f.status.device_name = name.into();
        f
    }

    #[test]
    fn the_room_from_last_time_opens_unless_the_user_already_chose() {
        let mut app = app();
        app.devices.clear();
        app.selected = None;
        app.last_room = Some("uuid-2".into());

        // The first room found is shown until the remembered one turns up.
        let _ = app.update(Message::Discovered(found(1, "Attic")));
        assert_eq!(app.selected.as_deref(), Some("uuid-1"));
        let _ = app.update(Message::Discovered(found(2, "Kitchen")));
        assert_eq!(app.selected.as_deref(), Some("uuid-2"));

        // Once the user has picked a room, discovery leaves the selection alone.
        let mut app = self::app();
        app.devices.clear();
        app.selected = None;
        app.last_room = Some("uuid-2".into());
        let _ = app.update(Message::Discovered(found(1, "Attic")));
        app.room_chosen = true;
        let _ = app.update(Message::Discovered(found(2, "Kitchen")));
        assert_eq!(app.selected.as_deref(), Some("uuid-1"));
    }

    #[test]
    fn a_remembered_room_that_never_answers_is_dropped_when_the_search_ends() {
        let mut app = app();
        app.devices.clear();
        app.selected = None;
        // Two rooms from last time; only the kitchen answers.
        for f in [found(1, "Attic"), found(2, "Kitchen")] {
            let mut d = Device::new(f, app.http.clone());
            d.confirmed = false;
            app.devices.push(d);
        }
        app.selected = Some("uuid-1".into());
        let _ = app.update(Message::Discovered(found(2, "Kitchen")));
        let _ = app.update(Message::DiscoveryFinished);
        let names: Vec<&str> = app.devices.iter().map(Device::name).collect();
        assert_eq!(names, ["Kitchen"]);
        // The room that was open is gone, so the one that is left opens.
        assert_eq!(app.selected.as_deref(), Some("uuid-2"));
    }

    #[test]
    fn a_room_found_at_a_new_address_is_asked_there() {
        let mut app = app();
        app.devices.clear();
        app.selected = None;
        let _ = app.update(Message::Discovered(found(1, "Attic")));
        assert_eq!(selected(&app).client.host(), "192.0.2.1");

        let mut moved = found(1, "Attic");
        moved.ip = IpAddr::from([192, 0, 2, 9]);
        moved.client = None;
        let _ = app.update(Message::Discovered(moved));
        assert_eq!(app.devices.len(), 1);
        assert_eq!(selected(&app).found.ip, IpAddr::from([192, 0, 2, 9]));
        assert_eq!(selected(&app).client.host(), "192.0.2.9");
    }

    #[test]
    fn escape_closes_the_innermost_thing_first() {
        let mut app = app();
        app.settings_detail = Some(crate::settings::Detail::Name);
        app.confirm = Some(Confirm::Restart);
        let esc = || {
            Message::Key(
                keyboard::Key::Named(keyboard::key::Named::Escape),
                keyboard::Modifiers::default(),
            )
        };
        let _ = app.update(esc());
        assert_eq!(app.confirm, None);
        assert!(app.settings_detail.is_some());
        let _ = app.update(esc());
        assert!(app.settings_detail.is_none());
    }
}
