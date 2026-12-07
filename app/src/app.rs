//! Application state and update logic (Elm architecture).
//!
//! Nothing blocks before the first frame: discovery runs as a background task that streams
//! devices in, and the selected device is polled once per second. Group topology (which
//! device leads which) is refreshed for all devices every few seconds.

use iced::futures::stream;
use iced::widget::image;
use iced::{Subscription, Task, Theme};
use std::collections::HashMap;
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

const DISCOVERY_WINDOW: Duration = Duration::from_secs(6);
const TOPOLOGY_INTERVAL: Duration = Duration::from_secs(4);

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
    /// UPnP connection, kept after the first queue call.
    pub renderer: Option<wiim_upnp::Renderer>,
    /// The preset list (UPnP `GetKeyMapping`), read when the Presets editor opens.
    pub key_map: Option<wiim_upnp::KeyMap>,
    /// Alarms (UPnP `GetAlarmQueue`), read when the Alarms editor opens.
    pub alarms: Option<Vec<wiim_upnp::Alarm>>,
}

impl Device {
    pub fn new(found: Found, http: reqwest::Client) -> Self {
        let client = Client::with_http(found.ip, http);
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
            renderer: None,
            key_map: None,
            alarms: None,
        }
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
    pub status_line: Option<String>,
    /// Volume being dragged (sent on release).
    pub volume_drag: Option<u8>,
    /// Seek position being dragged, in seconds.
    pub seek_drag: Option<f32>,
    pub art_cache: HashMap<String, image::Handle>,
    /// Group-wide volume being dragged.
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
    pub eq_confirm_delete: bool,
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
    pub(crate) poll_in_flight: bool,
    /// Up next shows move and remove buttons.
    pub queue_editing: bool,
    /// The preset waiting for "Clear preset N?" to be confirmed.
    pub preset_confirm: Option<u32>,
    /// The Bluetooth output editor's scan and pending action.
    pub bt: crate::bluetooth::BtState,
    /// The alarm being added or edited.
    pub alarm_form: Option<crate::alarms::AlarmForm>,
    /// The alarm waiting for "Delete this alarm?" to be confirmed.
    pub alarm_confirm: Option<String>,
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
    Polled(String, Result<PlayerStatus, String>),
    Meta(String, String, Option<MetaData>),
    Presets(String, Vec<Preset>),
    ArtLoaded(String, Option<Vec<u8>>),
    Send(Command),
    Sent(Result<(), String>),
    TogglePlay,
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    VolumeDrag(u8),
    /// Debounced volume send during a drag (sequence number).
    VolumeCommit(u64),
    VolumeRelease,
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
    GroupSent(Result<(), String>),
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
            status_line: None,
            volume_drag: None,
            seek_drag: None,
            art_cache: HashMap::new(),
            group_volume_drag: None,
            member_volume_drag: None,
            poll_in_flight: false,
            queue_editing: false,
            preset_confirm: None,
            alarm_form: None,
            alarm_confirm: None,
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
            eq_confirm_delete: false,
            balance_drag: None,
            mode: opts.mode.unwrap_or_default(),
            mode_forced: opts.mode.is_some(),
            gallery: (opts.screen == Some(Screen::Gallery)).then(crate::gallery::State::default),
            screenshot: opts.screen.filter(|_| opts.screenshot),
            demo,
            adding_device: false,
            volume_seq: 0,
            http: Client::default_http(),
        };
        let mut tasks = Vec::new();
        if demo {
            app.devices = crate::demo::devices(app.http.clone());
            app.selected = app.devices.first().map(Device::id);
            app.discovering = false;
        } else {
            tasks.push(discovery_task());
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
        Subscription::batch(subs)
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
        Task::perform(
            async move { client.exec(&cmd).await.map_err(|e| e.to_string()) },
            Message::GroupSent,
        )
    }

    fn add_device(&mut self, found: Found) -> Task<Message> {
        let id = found.id();
        if let Some(existing) = self.device_mut(&id) {
            existing.found = found;
            return Task::none();
        }
        self.devices.push(Device::new(found, self.http.clone()));
        self.devices.sort_by_key(|d| d.name().to_lowercase());
        if self.selected.is_none() {
            return self.select(id);
        }
        Task::none()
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
                None => Message::Sent(Ok(())),
            },
        )
    }

    fn select(&mut self, id: String) -> Task<Message> {
        self.bt = Default::default();
        self.preset_confirm = None;
        self.alarm_form = None;
        self.alarm_confirm = None;
        self.selected = Some(id.clone());
        self.volume_drag = None;
        self.rename_text.clear();
        self.max_volume_drag = None;
        self.settings_detail = None;
        self.confirm = None;
        self.seek_drag = None;
        self.eq_save_name.clear();
        self.eq_confirm_delete = false;
        self.balance_drag = None;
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
        self.poll_in_flight = true;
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
            poll_task(id.clone(), client),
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
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let client = d.client.clone();
        Task::perform(
            async move { client.exec(&cmd).await.map_err(|e| e.to_string()) },
            Message::Sent,
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SystemTheme(mode) => {
                if !self.mode_forced {
                    self.mode = mode.into();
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
            Message::Discovered(found) => self.add_device(found),
            Message::DiscoveryFinished => {
                self.discovering = false;
                if self.devices.is_empty() {
                    self.status_line = Some(
                        "No devices found. Make sure this computer is on the same network, or enter an IP address."
                            .into(),
                    );
                }
                Task::none()
            }
            Message::Rescan => {
                if self.discovering {
                    return Task::none();
                }
                self.discovering = true;
                self.status_line = None;
                discovery_task()
            }
            Message::ManualIpChanged(s) => {
                self.manual_ip = s;
                Task::none()
            }
            Message::AddManual => {
                let text = self.manual_ip.trim().to_string();
                let Ok(ip) = text.parse::<IpAddr>() else {
                    self.status_line = Some(format!("`{text}` is not a valid IP address"));
                    return Task::none();
                };
                self.status_line = Some(format!("Connecting to {ip}…"));
                let http = self.http.clone();
                Task::perform(wiim_discovery::probe(ip, http), move |f| {
                    Message::ManualResult(text.clone(), f)
                })
            }
            Message::ManualResult(text, found) => match found {
                Some(f) => {
                    self.manual_ip.clear();
                    self.status_line = None;
                    let id = f.id();
                    let t = self.add_device(f);
                    Task::batch([t, self.select(id)])
                }
                None => {
                    self.status_line = Some(format!("No WiiM device answered at {text}"));
                    Task::none()
                }
            },
            Message::Select(id) => {
                // Choosing a room leaves the (home-wide) Group rooms page.
                if self.tab == Tab::Rooms {
                    self.tab = Tab::NowPlaying;
                }
                self.select(id)
            }
            Message::Tick => {
                if self.poll_in_flight {
                    return Task::none();
                }
                let Some(d) = self.selected_device() else {
                    return Task::none();
                };
                let (id, client) = (d.id(), d.client.clone());
                self.poll_in_flight = true;
                poll_task(id, client)
            }
            Message::Polled(id, result) => {
                self.poll_in_flight = false;
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                match result {
                    Ok(p) => {
                        d.error = None;
                        let key = track_key(&p);
                        let need_meta = key != d.meta_key;
                        d.player = Some(p);
                        if need_meta {
                            d.meta_key = key.clone();
                            let client = d.client.clone();
                            // A new track moves the queue on, so read it again.
                            let queue = self.load_queue(&id, Duration::ZERO);
                            let meta = Task::perform(
                                async move { client.meta_info().await.ok().map(|m| m.meta) },
                                move |m| Message::Meta(id.clone(), key.clone(), m),
                            );
                            return Task::batch([meta, queue]);
                        }
                    }
                    Err(e) => d.error = Some(e),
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
                match d.art_url.clone() {
                    Some(url) if !self.art_cache.contains_key(&url) => {
                        let http = self.http.clone();
                        Task::perform(fetch_art(http, url.clone()), move |b| {
                            Message::ArtLoaded(url.clone(), b)
                        })
                    }
                    _ => Task::none(),
                }
            }
            Message::ArtLoaded(url, bytes) => {
                if let Some(b) = bytes {
                    self.art_cache.insert(url, image::Handle::from_bytes(b));
                }
                Task::none()
            }
            Message::Presets(id, presets) => {
                if let Some(d) = self.device_mut(&id) {
                    d.presets = presets;
                }
                Task::none()
            }
            Message::Send(cmd) => {
                let t = self.send(cmd);
                Task::batch([t, Task::done(Message::Tick)])
            }
            Message::Sent(r) => {
                if let Err(e) = r {
                    self.status_line = Some(e);
                }
                // refresh promptly after a command
                self.poll_in_flight = false;
                Task::done(Message::Tick)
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
                // Debounce: send ~80 ms after the last movement while dragging.
                Task::perform(tokio::time::sleep(Duration::from_millis(80)), move |_| {
                    Message::VolumeCommit(seq)
                })
            }
            Message::VolumeCommit(seq) => match self.volume_drag {
                Some(v) if seq == self.volume_seq => {
                    // Show the sent value until the next poll confirms it. The dial has no
                    // release event, so the drag value is cleared here rather than on release.
                    if let Some(p) = self
                        .selected
                        .clone()
                        .and_then(|id| self.device_mut(&id))
                        .and_then(|d| d.player.as_mut())
                    {
                        p.vol = Some(v as i64);
                    }
                    self.volume_drag = None;
                    self.send(Command::Volume(v))
                }
                _ => Task::none(),
            },
            Message::BackgroundPolled(id, player) => {
                if let (Some(d), Some(p)) = (self.device_mut(&id), player) {
                    d.player = Some(p);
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
                // optimistic local update so the slider doesn't snap back before the next poll
                if let Some(p) = self
                    .selected
                    .clone()
                    .and_then(|id| self.device_mut(&id))
                    .and_then(|d| d.player.as_mut())
                {
                    p.vol = Some(v as i64);
                }
                self.send(Command::Volume(v))
            }
            Message::SeekDrag(s) => {
                self.seek_drag = Some(s);
                Task::none()
            }
            Message::SeekRelease => {
                let Some(s) = self.seek_drag.take() else {
                    return Task::none();
                };
                if let Some(p) = self
                    .selected
                    .clone()
                    .and_then(|id| self.device_mut(&id))
                    .and_then(|d| d.player.as_mut())
                {
                    p.curpos = Some((s * 1000.0) as i64);
                }
                self.send(Command::Seek(s as u32))
            }
            Message::SelectInput(src) => self.send(Command::Switch(src)),
            Message::SetTab(tab) => {
                self.tab = tab;
                self.confirm = None;
                self.eq_confirm_delete = false;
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
                if let Some(d) = self.device_mut(&id) {
                    d.settings = Some(data);
                }
                Task::none()
            }
            Message::SettingsDetail(detail) => {
                self.settings_detail = (self.settings_detail != Some(detail)).then_some(detail);
                self.rename_text.clear();
                self.preset_confirm = None;
                self.alarm_form = None;
                self.alarm_confirm = None;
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
                // Switches and choices show the change at once; the reload confirms it.
                if matches!(
                    cmd,
                    Command::SetStatusLight(_)
                        | Command::SetVolumeLight(_)
                        | Command::SetStandbyAfter(_)
                        | Command::SetLowPriorityPromptDisabled(_)
                ) && let Some(d) = self.selected.clone().and_then(|id| self.device_mut(&id))
                {
                    crate::demo::apply(d, &cmd);
                }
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
                    self.status_line = Some(e);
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
                Task::none()
            }
            Message::MaxVolumeRelease => {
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
                let (cmd, note) = match c {
                    Confirm::Reboot => (Command::Reboot, format!("{name} is restarting…")),
                    Confirm::FactoryReset => (
                        Command::RestoreToDefault,
                        format!(
                            "{name} is resetting to factory defaults; set it up again with the WiiM Home app."
                        ),
                    ),
                };
                self.status_line = Some(note);
                self.send(cmd)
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
            Message::SendTo(ip, cmd) => self.send_to(ip, cmd),
            Message::GroupSent(r) => {
                if let Err(e) = r {
                    self.status_line = Some(e);
                }
                // Firmware needs a moment to settle group changes; refresh now and again shortly.
                self.topology_in_flight = 0;
                Task::batch([
                    Task::done(Message::TopologyTick),
                    Task::perform(tokio::time::sleep(Duration::from_millis(1500)), |_| {
                        Message::TopologyTick
                    }),
                ])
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
                self.send_to(member, Command::JoinGroup(leader))
            }
            Message::GroupVolumeDrag(ip, v) => {
                self.group_volume_drag = Some((ip, v));
                Task::none()
            }
            Message::GroupVolumeRelease => {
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
                Task::none()
            }
            Message::MemberVolumeRelease => {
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

fn discovery_task() -> Task<Message> {
    // `discover` must run inside the Tokio runtime, so start it from within the stream.
    let s = stream::once(async { wiim_discovery::discover(DISCOVERY_WINDOW) }).flat_map(|rx| {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Reboot,
    FactoryReset,
}

pub(crate) fn load_settings_task(id: String, client: Client) -> Task<Message> {
    Task::perform(crate::settings::load(client), move |d| {
        Message::SettingsLoaded(id.clone(), d)
    })
}

fn poll_task(id: String, client: Client) -> Task<Message> {
    Task::perform(
        async move { client.player_status().await.map_err(|e| e.to_string()) },
        move |r| Message::Polled(id.clone(), r),
    )
}

async fn fetch_art(http: reqwest::Client, url: String) -> Option<Vec<u8>> {
    let resp = http.get(&url).send().await.ok()?.error_for_status().ok()?;
    resp.bytes().await.ok().map(|b| b.to_vec())
}

use iced::futures::StreamExt as _;
