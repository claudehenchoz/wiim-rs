//! The Library tab: browse UPnP / DLNA media servers (a NAS, a computer, a USB drive shared by
//! a WiiM) and play a folder on the selected room, or find an internet radio station and play
//! it.

use crate::app::{App, Message, Tab};
use crate::fmt;
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{HIT, SP4, SP8, SP12, SP16, dim};
use crate::theme::{button as btn, text as tx, widget};
use iced::widget::{Space, button, column, container, row};
use iced::{Alignment, Element, Length, Padding, Task};
use std::time::Duration;
use wiim_radio::Station;
use wiim_upnp::{Entry, MediaServer, MediaTrack, Page, Renderer};

/// Stations listed at once.
const STATIONS: u32 = 40;

/// The Library's two halves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Servers,
    Radio,
}

/// How long to listen for media servers.
const SEARCH: Duration = Duration::from_secs(3);
/// Entries read from one folder.
const MAX_ENTRIES: usize = wiim_upnp::MAX_QUEUE;
/// Wait before reading the new queue after starting a folder.
const SETTLE: Duration = Duration::from_millis(1500);

/// What the Library tab shows.
#[derive(Debug, Default)]
pub struct Library {
    /// Servers found by the last search; `None` before the first one.
    pub servers: Option<Vec<MediaServer>>,
    pub searching: bool,
    /// Servers that answered the search under way.
    fresh: Vec<String>,
    /// The open server, as an index into `servers`.
    pub server: Option<usize>,
    /// The folders opened in it, top first: (object id, title).
    pub path: Vec<(String, String)>,
    /// The open folder's entries, once read.
    pub page: Option<Page>,
    pub mode: Mode,
    /// The radio search box.
    pub query: String,
    /// Stations found by the last radio search; `None` before the first one.
    pub stations: Option<Vec<Station>>,
    /// Numbers radio searches, so a slow answer can't replace a newer one.
    radio_seq: u64,
    pub radio_loading: bool,
    /// The open folder couldn't be read; the page offers Retry.
    pub folder_failed: bool,
    /// The radio directory couldn't be reached; the page offers Retry.
    pub radio_failed: bool,
    /// The track or station being started (its row shows "Starting…").
    pub starting: bool,
}

impl Library {
    fn open_server(&self) -> Option<&MediaServer> {
        self.servers.as_ref()?.get(self.server?)
    }

    /// The object id of the open folder.
    fn folder(&self) -> &str {
        self.path.last().map_or(wiim_upnp::ROOT, |(id, _)| id)
    }
}

#[derive(Debug, Clone)]
pub enum LibraryMsg {
    Search,
    /// A server answered the search.
    ServerFound(MediaServer),
    /// The search is over.
    SearchDone,
    OpenServer(usize),
    /// Open a folder inside the current one.
    Open(String, String),
    /// Go back to depth N of the path (0 = the server's top; `None` = the server list).
    Up(Option<usize>),
    /// A folder's entries, tagged with its object id.
    Loaded(String, Result<Page, String>),
    /// Play the open folder on the selected room from track N (1-based).
    Play(u32),
    Played(String, Box<Option<Renderer>>, Result<(), String>),
    Mode(Mode),
    Query(String),
    /// Search radio stations for the query (popular stations when it is empty).
    RadioSearch,
    Stations(u64, Result<Vec<Station>, String>),
    /// Play station N of the list on the selected room.
    PlayStation(usize),
    /// Read the open folder again after a failed load.
    Retry,
}

impl App {
    /// Called when the Library tab opens: search once.
    pub(crate) fn library_open(&mut self) -> Task<Message> {
        let lib = &self.library;
        match lib.mode {
            Mode::Servers if lib.servers.is_none() && !lib.searching => {
                self.update_library(LibraryMsg::Search)
            }
            Mode::Radio if lib.stations.is_none() && !lib.radio_loading => {
                self.update_library(LibraryMsg::RadioSearch)
            }
            _ => Task::none(),
        }
    }

    pub(crate) fn update_library(&mut self, msg: LibraryMsg) -> Task<Message> {
        let lib = &mut self.library;
        match msg {
            LibraryMsg::Search => {
                if self.demo {
                    lib.servers = Some(crate::demo::media_servers());
                    return Task::none();
                }
                lib.searching = true;
                lib.fresh.clear();
                // Each server is listed the moment it answers.
                use iced::futures::{StreamExt as _, stream};
                let found =
                    stream::once(async { wiim_discovery::media_servers(SEARCH) }).flat_map(|rx| {
                        stream::unfold(rx, |mut rx| async move {
                            let server = rx.recv().await?;
                            Some((Message::Library(LibraryMsg::ServerFound(server)), rx))
                        })
                    });
                Task::stream(found.chain(stream::once(async {
                    Message::Library(LibraryMsg::SearchDone)
                })))
            }
            LibraryMsg::ServerFound(server) => {
                lib.fresh.push(server.id().to_string());
                let servers = lib.servers.get_or_insert_default();
                if servers.iter().any(|s| s.id() == server.id()) {
                    return Task::none();
                }
                // Listed by name; the open server keeps its place.
                let name = server.name().to_lowercase();
                let at = servers.partition_point(|s| s.name().to_lowercase() <= name);
                servers.insert(at, server);
                if let Some(open) = &mut lib.server
                    && at <= *open
                {
                    *open += 1;
                }
                Task::none()
            }
            LibraryMsg::SearchDone => {
                lib.searching = false;
                // Servers that no longer answer leave the list; the open one stays open
                // if it is still there.
                let open = lib.open_server().map(|s| s.id().to_string());
                let fresh = std::mem::take(&mut lib.fresh);
                let servers = lib.servers.get_or_insert_default();
                servers.retain(|s| fresh.iter().any(|id| id == s.id()));
                lib.server = open.and_then(|id| servers.iter().position(|s| s.id() == id));
                if lib.server.is_none() {
                    lib.path.clear();
                    lib.page = None;
                }
                Task::none()
            }
            LibraryMsg::OpenServer(i) => {
                lib.server = Some(i);
                lib.path.clear();
                self.browse()
            }
            LibraryMsg::Open(id, title) => {
                lib.path.push((id, title));
                self.browse()
            }
            LibraryMsg::Up(None) => {
                lib.server = None;
                lib.path.clear();
                lib.page = None;
                Task::none()
            }
            LibraryMsg::Up(Some(depth)) => {
                lib.path.truncate(depth);
                self.browse()
            }
            LibraryMsg::Loaded(id, result) => {
                // A folder that is no longer open answered late.
                if lib.folder() != id {
                    return Task::none();
                }
                match result {
                    Ok(page) => lib.page = Some(page),
                    Err(e) => {
                        lib.folder_failed = true;
                        self.fail("open the folder", e);
                    }
                }
                Task::none()
            }
            LibraryMsg::Retry => self.browse(),
            LibraryMsg::Play(start) => self.play_folder(start),
            LibraryMsg::Mode(mode) => {
                lib.mode = mode;
                self.library_open()
            }
            LibraryMsg::Query(q) => {
                lib.query = q;
                Task::none()
            }
            LibraryMsg::RadioSearch => {
                if self.demo {
                    lib.stations = Some(crate::demo::stations());
                    return Task::none();
                }
                lib.radio_seq += 1;
                lib.radio_loading = true;
                lib.radio_failed = false;
                let (seq, query) = (lib.radio_seq, lib.query.trim().to_string());
                Task::perform(
                    async move {
                        let dir = wiim_radio::Directory::default();
                        let list = if query.is_empty() {
                            dir.popular(STATIONS).await
                        } else {
                            dir.search(&query, STATIONS).await
                        };
                        list.map_err(|e| e.to_string())
                    },
                    move |r| Message::Library(LibraryMsg::Stations(seq, r)),
                )
            }
            LibraryMsg::Stations(seq, result) => {
                if seq != lib.radio_seq {
                    return Task::none();
                }
                lib.radio_loading = false;
                match result {
                    Ok(list) => lib.stations = Some(list),
                    Err(e) => {
                        lib.radio_failed = true;
                        self.fail("reach the radio directory", e);
                    }
                }
                Task::none()
            }
            LibraryMsg::PlayStation(i) => self.play_station(i),
            LibraryMsg::Played(id, renderer, result) => {
                if let Some(d) = self.device_mut(&id)
                    && renderer.is_some()
                {
                    d.renderer = *renderer;
                }
                self.library.starting = false;
                match result {
                    Ok(()) => {
                        self.tab = Tab::NowPlaying;
                        Task::batch([self.load_queue(&id, SETTLE), self.refresh_player()])
                    }
                    Err(e) => {
                        self.fail("start playing", e);
                        Task::none()
                    }
                }
            }
        }
    }

    /// Read the open folder.
    fn browse(&mut self) -> Task<Message> {
        let lib = &mut self.library;
        lib.page = None;
        lib.folder_failed = false;
        let id = lib.folder().to_string();
        if self.demo {
            lib.page = Some(crate::demo::media_page(&id));
            return Task::none();
        }
        let Some(server) = lib.open_server().cloned() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let page = server
                    .browse_all(&id, MAX_ENTRIES)
                    .await
                    .map_err(|e| e.to_string());
                (id, page)
            },
            |(id, page)| Message::Library(LibraryMsg::Loaded(id, page)),
        )
    }

    fn play_station(&mut self, i: usize) -> Task<Message> {
        let Some(s) = self
            .library
            .stations
            .as_ref()
            .and_then(|l| l.get(i))
            .cloned()
        else {
            return Task::none();
        };
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        if self.demo {
            return Task::none();
        }
        let (id, ip, renderer) = (d.id(), d.found.ip, d.renderer.clone());
        self.library.starting = true;
        Task::perform(
            async move {
                let r = match renderer {
                    Some(r) => r,
                    None => {
                        match Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                            .await
                        {
                            Ok(r) => r,
                            Err(e) => return (None, Err(e.to_string())),
                        }
                    }
                };
                let res = r
                    .play_station(&s.name, &s.url, &s.favicon)
                    .await
                    .map_err(|e| e.to_string());
                (Some(r), res)
            },
            move |(r, res)| Message::Library(LibraryMsg::Played(id.clone(), Box::new(r), res)),
        )
    }

    fn play_folder(&mut self, start: u32) -> Task<Message> {
        let lib = &self.library;
        let Some(page) = &lib.page else {
            return Task::none();
        };
        let tracks: Vec<MediaTrack> = page.tracks().cloned().collect();
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        if tracks.is_empty() || self.demo {
            return Task::none();
        }
        let name = lib
            .path
            .last()
            .map(|(_, t)| t.clone())
            .or_else(|| lib.open_server().map(|s| s.name().to_string()))
            .unwrap_or_default();
        let folder = lib.folder().to_string();
        let (id, ip, renderer) = (d.id(), d.found.ip, d.renderer.clone());
        self.library.starting = true;
        Task::perform(
            async move {
                let r = match renderer {
                    Some(r) => r,
                    None => {
                        match Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                            .await
                        {
                            Ok(r) => r,
                            Err(e) => return (None, Err(e.to_string())),
                        }
                    }
                };
                let res = r
                    .play_tracks(&name, &folder, &tracks, start)
                    .await
                    .map_err(|e| e.to_string());
                (Some(r), res)
            },
            move |(r, res)| Message::Library(LibraryMsg::Played(id.clone(), Box::new(r), res)),
        )
    }
}

/// "USB Disk" and "Living room speaker" from "Living room speaker:USB Disk".
fn server_names(s: &MediaServer) -> (String, String) {
    let name = s.name();
    match name.rsplit_once(':') {
        Some((host, share)) if !share.trim().is_empty() => {
            (share.trim().to_string(), host.trim().to_string())
        }
        _ => (name.to_string(), s.description.model_name.clone()),
    }
}

/// A row that opens something: title, an optional detail and a chevron.
fn nav_row<'a>(title: String, detail: String, msg: Message) -> Element<'a, Message> {
    let mut info = column![widget::one_line(tx::body(title))];
    if !detail.is_empty() {
        info = info.push(widget::one_line(tx::small(detail)));
    }
    button(
        row![
            info.width(Length::Fill),
            icon::icon(Icon::ChevronRight, icon::SMALL).style(tx::muted),
        ]
        .spacing(SP12)
        .align_y(Alignment::Center)
        .padding(Padding::from([dim::ROW_PAD, 0.0])),
    )
    .width(Length::Fill)
    .padding(0)
    .style(btn::list_row)
    .on_press(msg)
    .into()
}

pub fn view<'a>(app: &'a App) -> Element<'a, Message> {
    let switch = widget::segmented(
        &[(Mode::Servers, "Media servers"), (Mode::Radio, "Radio")],
        Some(app.library.mode),
        |m| Message::Library(LibraryMsg::Mode(m)),
    );
    let body = match app.library.mode {
        Mode::Servers => servers_view(app),
        Mode::Radio => radio_view(app),
    };
    let mut page = column![].spacing(SP16);
    // A follower can browse, but playing is up to its leader.
    if let Some(note) = app
        .selected_device()
        .and_then(|d| crate::now_playing::follower_note(app, d))
    {
        page = page.push(note);
    }
    page.push(switch).push(body).into()
}

/// Whether the selected room can start something: it answers and leads itself.
fn can_play(app: &App) -> bool {
    app.selected_device()
        .is_some_and(|d| !d.is_slave() && !d.is_offline())
        && !app.library.starting
}

fn radio_view<'a>(app: &'a App) -> Element<'a, Message> {
    let lib = &app.library;
    let playable = can_play(app);
    let search = row![
        widget::field("Search stations", &lib.query)
            .on_input(|s| Message::Library(LibraryMsg::Query(s)))
            .on_submit(Message::Library(LibraryMsg::RadioSearch)),
        widget::action(
            if lib.radio_loading {
                "Searching…"
            } else {
                "Search"
            },
            btn::secondary,
            (!lib.radio_loading).then_some(Message::Library(LibraryMsg::RadioSearch)),
        ),
    ]
    .spacing(SP8)
    .align_y(Alignment::Center);

    let heading = if lib.query.trim().is_empty() || lib.stations.is_none() {
        "Most listened".to_string()
    } else {
        format!("Stations matching “{}”", lib.query.trim())
    };
    let body: Element<'_, Message> = match &lib.stations {
        _ if lib.radio_loading => widget::note("Searching…"),
        _ if lib.radio_failed => widget::note_with_action(
            "Couldn't reach the radio directory.",
            "Retry",
            Message::Library(LibraryMsg::RadioSearch),
        ),
        None => widget::note("Searching…"),
        Some(list) if list.is_empty() => widget::note("No stations found."),
        Some(list) => widget::separated(list.iter().enumerate().map(|(i, s)| {
            let r = column![
                widget::one_line(tx::body(s.name.clone())),
                widget::one_line(tx::small(s.summary()))
            ]
            .width(Length::Fill)
            .padding(Padding::from([dim::ROW_PAD, 0.0]));
            if playable {
                button(r)
                    .width(Length::Fill)
                    .padding(0)
                    .style(btn::list_row)
                    .on_press(Message::Library(LibraryMsg::PlayStation(i)))
                    .into()
            } else {
                container(r).width(Length::Fill).into()
            }
        })),
    };
    let mut panel = column![search, tx::label(&heading), body].spacing(SP12);
    let shown = lib.stations.as_ref().map_or(0, Vec::len);
    if shown >= STATIONS as usize && !lib.radio_loading {
        panel = panel.push(tx::small(format!(
            "Showing the first {shown}. Search to narrow it down."
        )));
    }
    panel = panel.push(tx::small(
        "Stations come from radio-browser.info, a free community directory.",
    ));
    widget::panel(panel)
}

fn servers_view<'a>(app: &'a App) -> Element<'a, Message> {
    let lib = &app.library;
    let playable = can_play(app);

    // Where we are: Media servers › USB Disk › Music › …
    let crumb = |label: String, msg: Option<Message>| -> Element<'a, Message> {
        match msg {
            Some(m) => widget::action(label, btn::quiet, Some(m))
                .padding(Padding::from([0.0, SP8]))
                .into(),
            None => container(tx::control_medium(label))
                .padding(Padding::from([0.0, SP8]))
                .center_y(HIT)
                .into(),
        }
    };
    let sep = || icon::icon(Icon::ChevronRight, icon::SMALL).style(tx::muted);
    let mut trail = row![]
        .spacing(SP4)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    let open = lib.open_server();
    trail = trail.push(crumb(
        "Media servers".into(),
        open.is_some()
            .then_some(Message::Library(LibraryMsg::Up(None))),
    ));
    if let Some(s) = open {
        trail = trail.push(sep());
        trail = trail.push(crumb(
            server_names(s).0,
            (!lib.path.is_empty()).then_some(Message::Library(LibraryMsg::Up(Some(0)))),
        ));
        for (depth, (_, title)) in lib.path.iter().enumerate() {
            trail = trail.push(sep());
            let last = depth + 1 == lib.path.len();
            trail = trail.push(crumb(
                title.clone(),
                (!last).then_some(Message::Library(LibraryMsg::Up(Some(depth + 1)))),
            ));
        }
    }

    let tracks = lib.page.as_ref().map_or(0, |p| p.tracks().count());
    let action: Element<'_, Message> = if open.is_none() {
        widget::action(
            if lib.searching {
                "Searching…"
            } else {
                "Search again"
            },
            btn::secondary,
            (!lib.searching).then_some(Message::Library(LibraryMsg::Search)),
        )
        .into()
    } else if tracks > 0 {
        widget::action(
            if lib.starting {
                "Starting…"
            } else {
                "Play all"
            },
            btn::secondary,
            playable.then_some(Message::Library(LibraryMsg::Play(1))),
        )
        .into()
    } else {
        Space::new().into()
    };
    let header = row![trail.wrap(), action]
        .spacing(SP12)
        .align_y(Alignment::Center);

    let body: Element<'_, Message> = match (open, &lib.servers) {
        (None, None) => widget::note("Searching for media servers…"),
        (None, Some(servers)) if servers.is_empty() => widget::note(
            "No media servers found. A computer, a NAS or a WiiM with a USB drive can share music here.",
        ),
        (None, Some(servers)) => widget::separated(servers.iter().enumerate().map(|(i, s)| {
            let (name, host) = server_names(s);
            nav_row(name, host, Message::Library(LibraryMsg::OpenServer(i)))
        })),
        (Some(_), _) => match &lib.page {
            None if lib.folder_failed => widget::note_with_action(
                "Couldn't open this folder.",
                "Retry",
                Message::Library(LibraryMsg::Retry),
            ),
            None => widget::note("Loading…"),
            Some(p) if p.entries.is_empty() => widget::note("This folder is empty."),
            Some(p) => {
                let mut n = 0;
                widget::separated(p.entries.iter().map(|e| match e {
                    Entry::Folder(f) => nav_row(
                        f.title.clone(),
                        f.children.map(|c| c.to_string()).unwrap_or_default(),
                        Message::Library(LibraryMsg::Open(f.id.clone(), f.title.clone())),
                    ),
                    Entry::Track(t) => {
                        n += 1;
                        track_row(
                            t,
                            n,
                            playable.then_some(Message::Library(LibraryMsg::Play(n))),
                        )
                    }
                }))
            }
        },
    };

    let mut panel = column![header, body].spacing(SP8);
    if let Some(p) = &lib.page
        && open.is_some()
        && (p.total as usize) > p.entries.len()
    {
        panel = panel.push(tx::small(format!(
            "Showing the first {} of {}.",
            p.entries.len(),
            p.total
        )));
    }
    widget::panel(panel)
}

fn track_row<'a>(t: &MediaTrack, n: u32, play: Option<Message>) -> Element<'a, Message> {
    let mut info = column![widget::one_line(tx::body(t.title.clone()))];
    if !t.artist.is_empty() {
        info = info.push(widget::one_line(tx::small(t.artist.clone())));
    }
    let mut r = row![
        widget::number(tx::small(n.to_string()), dim::PRESET_NUMBER),
        info.width(Length::Fill),
    ]
    .spacing(SP12)
    .align_y(Alignment::Center);
    if let Some(len) = t.duration {
        r = r.push(widget::number(
            tx::small(fmt::duration(len)),
            dim::QUEUE_TIME,
        ));
    }
    let r = r.padding(Padding::from([dim::ROW_PAD, 0.0]));
    match play {
        Some(m) => button(r)
            .width(Length::Fill)
            .padding(0)
            .style(btn::list_row)
            .on_press(m)
            .into(),
        None => container(r).width(Length::Fill).into(),
    }
}
