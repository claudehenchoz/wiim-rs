//! The window shell: sidebar (rooms), room header with tabs, and the page for the active
//! tab. Now playing lives in `now_playing.rs`.

use crate::app::{App, Device, Message, NoticeKind, Tab};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{
    BORDER, HIT, SECTION_GAP, SP4, SP8, SP12, SP16, SP24, WINDOW_PAD_TOP, WINDOW_PAD_X, dim,
};
use crate::theme::{button as btn, container as cont, rule as rl, text as tx, widget};
use iced::widget::tooltip::Position;
use iced::widget::{button, column, container, responsive, row, rule, scrollable, space};
use iced::{Alignment, Element, Fill, Padding};
use wiim_proto::PlaybackState;

pub fn view(app: &App) -> Element<'_, Message> {
    crate::timing::mark("first view");
    if let Some(g) = &app.gallery {
        return crate::gallery::view(g).map(Message::Gallery);
    }
    responsive(move |size| {
        crate::timing::mark("first layout");
        let body: Element<'_, Message> = if size.width < dim::COMPACT_MAX {
            // A small window becomes the compact remote.
            crate::compact::view(app)
        } else if size.width < dim::NARROW {
            column![room_picker(app), main_pane(app, size.width)]
                .height(Fill)
                .into()
        } else {
            let main_width = size.width - dim::SIDEBAR - BORDER;
            row![
                sidebar(app),
                rule::vertical(BORDER).style(rl::line),
                main_pane(app, main_width)
            ]
            .height(Fill)
            .into()
        };
        let mut root = column![container(body).height(Fill)];
        if let Some(n) = notice(app) {
            root = root.push(rule::horizontal(BORDER).style(rl::line));
            root = root.push(n);
        }
        container(root)
            .width(Fill)
            .height(Fill)
            .style(cont::ground)
            .into()
    })
    .into()
}

/// The one-line message at the bottom of the window, on every layout. Failures are in
/// `ink`, passing information in `muted`; it clears itself, or with its close button.
fn notice(app: &App) -> Option<Element<'_, Message>> {
    let n = app.notice.as_ref()?;
    let text = match n.kind {
        NoticeKind::Error => tx::control(n.text.as_str()),
        NoticeKind::Info => tx::control(n.text.as_str()).style(tx::muted),
    };
    Some(
        container(
            row![
                container(text).width(Fill),
                widget::tip(
                    widget::small_icon_button(Icon::Close, Some(Message::DismissNotice)),
                    "Dismiss",
                    Position::Top,
                ),
            ]
            .spacing(SP12)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            left: SP16,
            right: SP4,
            ..Padding::ZERO
        })
        .width(Fill)
        .into(),
    )
}

/// "Searching…" while discovery runs, else how many rooms it found.
fn found_count(app: &App) -> String {
    if app.discovering {
        "Searching…".to_string()
    } else {
        format!("{} found", app.devices.len())
    }
}

/// The address field with Add and Search again, shown by "Add device by IP".
fn add_device_form(app: &App) -> Element<'_, Message> {
    column![
        widget::field("192.168.1.20", &app.manual_ip)
            .on_input(Message::ManualIpChanged)
            .on_submit(Message::AddManual),
        row![
            widget::action(
                "Add",
                btn::secondary,
                (!app.manual_ip.trim().is_empty()).then_some(Message::AddManual)
            ),
            widget::action(
                if app.discovering {
                    "Searching…"
                } else {
                    "Search again"
                },
                btn::secondary,
                (!app.discovering).then_some(Message::Rescan)
            ),
        ]
        .spacing(SP8),
    ]
    .spacing(SP8)
    .into()
}

/// "WiiM Amp · playing", "Audio Pro A10 · with Living room", "WiiM Pro Plus · standby".
fn room_state(app: &App, d: &Device) -> String {
    if let Some(m) = app.master_of(d) {
        return format!("with {}", m.name());
    }
    if d.error.is_some() {
        return "offline".into();
    }
    match d.player.as_ref().map(|p| p.state()) {
        Some(PlaybackState::Playing) => "playing".into(),
        Some(PlaybackState::Paused) => "paused".into(),
        Some(PlaybackState::Loading) => "loading".into(),
        _ => "standby".into(),
    }
}

/// A room plays when it does, or when its group leader does.
fn room_playing(app: &App, d: &Device) -> bool {
    d.error.is_none() && app.master_of(d).map_or(d.is_playing(), Device::is_playing)
}

/// Leaders and standalone rooms, each followed by its members.
pub(crate) fn rooms_in_order(app: &App) -> Vec<&Device> {
    let mut out = Vec::new();
    for d in app.devices.iter().filter(|d| app.master_of(d).is_none()) {
        out.push(d);
        out.extend(app.members_of(d));
    }
    out
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let header = row![
        tx::brand("wiim-rs"),
        space::horizontal(),
        tx::small(found_count(app))
    ]
    .align_y(Alignment::Center)
    .padding(Padding::from([0.0, SP8]));

    let mut rooms = column![container(tx::label("Rooms")).padding(Padding {
        left: SP8,
        right: SP8,
        bottom: SP8,
        top: 0.0
    })]
    .spacing(SP4);
    for d in rooms_in_order(app) {
        let selected = app.selected.as_deref() == Some(d.id().as_str());
        rooms = rooms.push(
            button(
                row![
                    widget::room_dot(room_playing(app, d)),
                    column![
                        widget::one_line(tx::body_medium(d.name().to_string())),
                        widget::one_line(tx::small(format!(
                            "{} · {}",
                            d.product,
                            room_state(app, d)
                        ))),
                    ]
                ]
                .spacing(SP12)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding(Padding::from([SP8, SP8]))
            .style(btn::row(selected && app.tab != Tab::Rooms))
            .on_press(Message::Select(d.id())),
        );
    }

    let quiet = |i: Icon, label: &'static str, msg: Message| {
        button(
            row![icon::icon(i, icon::SMALL), tx::body(label)]
                .spacing(SP12)
                .align_y(Alignment::Center),
        )
        .width(Fill)
        .height(HIT)
        .padding(Padding::from([0.0, SP8]))
        .style(btn::quiet)
        .on_press(msg)
    };
    let group = button(
        container(
            row![icon::icon(Icon::Link, icon::SMALL), tx::body("Group rooms")]
                .spacing(SP12)
                .align_y(Alignment::Center),
        )
        .center_y(Fill),
    )
    .width(Fill)
    .height(HIT)
    .padding(Padding::from([0.0, SP8]))
    .style(btn::row(app.tab == Tab::Rooms))
    .on_press(Message::SetTab(Tab::Rooms));

    let mut bottom = column![].spacing(SP8);
    if app.adding_device {
        bottom = bottom.push(add_device_form(app));
    }
    bottom = bottom.push(quiet(
        if app.adding_device {
            Icon::Close
        } else {
            Icon::Plus
        },
        "Add device by IP",
        Message::ToggleAddDevice,
    ));

    container(
        column![
            header,
            scrollable(column![rooms, group].spacing(SP24))
                .height(Fill)
                .style(crate::theme::scrollable::thin),
            bottom
        ]
        .spacing(SP24),
    )
    .width(dim::SIDEBAR)
    .height(Fill)
    .padding(Padding::from([WINDOW_PAD_TOP, SP16]))
    .into()
}

/// Narrow windows: the rooms become a row of buttons at the top, with Group rooms and Add
/// device as icons at the end.
fn room_picker(app: &App) -> Element<'_, Message> {
    let mut r = row![tx::brand("wiim-rs")]
        .spacing(SP8)
        .align_y(Alignment::Center);
    for d in rooms_in_order(app) {
        let selected = app.selected.as_deref() == Some(d.id().as_str());
        r = r.push(
            button(
                container(
                    row![
                        widget::room_dot(room_playing(app, d)),
                        tx::body_medium(d.name().to_string())
                    ]
                    .spacing(SP8)
                    .align_y(Alignment::Center),
                )
                .center_y(Fill),
            )
            .height(HIT)
            .padding(Padding::from([0.0, SP12]))
            .style(btn::row(selected && app.tab != Tab::Rooms))
            .on_press(Message::Select(d.id())),
        );
    }
    if app.discovering {
        r = r.push(container(tx::small("Searching…")).padding(Padding::from([0.0, SP8])));
    }
    let icon_row = |i: Icon, selected: bool, msg: Message| {
        button(container(icon::icon(i, icon::REGULAR)).center(Fill))
            .width(HIT)
            .height(HIT)
            .padding(0)
            .style(btn::row(selected))
            .on_press(msg)
    };
    let tools = row![
        widget::tip(
            icon_row(
                Icon::Link,
                app.tab == Tab::Rooms,
                Message::SetTab(Tab::Rooms)
            ),
            "Group rooms",
            Position::Bottom,
        ),
        widget::tip(
            icon_row(
                if app.adding_device {
                    Icon::Close
                } else {
                    Icon::Plus
                },
                app.adding_device,
                Message::ToggleAddDevice,
            ),
            "Add device by IP",
            Position::Bottom,
        ),
    ]
    .spacing(SP4);
    let mut bar = column![
        row![
            scrollable(r)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::default()
                ))
                .width(Fill)
                .style(crate::theme::scrollable::thin),
            tools,
        ]
        .spacing(SP8)
        .align_y(Alignment::Center)
    ]
    .spacing(SP12);
    if app.adding_device {
        bar = bar.push(container(add_device_form(app)).max_width(dim::SIDEBAR + dim::SIDEBAR));
    }
    column![
        container(bar).padding(Padding::from([SP12, SP16])),
        rule::horizontal(BORDER).style(rl::line),
    ]
    .into()
}

/// "WiiM Amp · grouped with Kitchen".
fn room_subtitle(app: &App, d: &Device) -> String {
    let mut s = d.product.clone();
    if let Some(m) = app.master_of(d) {
        s.push_str(&format!(" · grouped with {}", m.name()));
    } else {
        let members: Vec<&str> = app.members_of(d).map(Device::name).collect();
        if !members.is_empty() {
            s.push_str(&format!(" · grouped with {}", members.join(", ")));
        }
    }
    s
}

/// Page padding: 28 top, 40 on the other sides.
const PAGE_PADDING: Padding = Padding {
    top: WINDOW_PAD_TOP,
    right: WINDOW_PAD_X,
    bottom: WINDOW_PAD_X,
    left: WINDOW_PAD_X,
};

/// A page scrolls as a whole. Its content stops growing at `dim::CONTENT_MAX`.
fn page<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(
        container(container(content).max_width(dim::CONTENT_MAX))
            .padding(PAGE_PADDING)
            .width(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(crate::theme::scrollable::thin)
    .into()
}

fn main_pane(app: &App, width: f32) -> Element<'_, Message> {
    let content_width = (width - 2.0 * WINDOW_PAD_X).min(dim::CONTENT_MAX);
    // Group rooms is about the whole home, so it has no room header or tabs.
    if app.tab == Tab::Rooms {
        return page(crate::rooms::view(app, content_width));
    }
    let Some(d) = app.selected_device() else {
        let empty: Element<'_, Message> = if app.discovering {
            widget::note("Searching for rooms on this network…")
        } else {
            widget::note_with_action(
                "No rooms found. Add a device by IP if yours isn't listed.",
                "Search again",
                Message::Rescan,
            )
        };
        return container(empty).center(Fill).padding(WINDOW_PAD_X).into();
    };
    let header = column![
        row![
            column![
                tx::title(d.name().to_string()),
                tx::body(room_subtitle(app, d)).style(tx::muted),
            ]
            .spacing(SP4)
            .width(Fill),
            tx::small(d.found.ip.to_string()),
        ]
        .align_y(Alignment::End),
        widget::tabs(
            &[
                (Tab::NowPlaying, "Now playing"),
                (Tab::Library, "Library"),
                (Tab::Eq, "Sound"),
                (Tab::Settings, "Settings"),
            ],
            app.tab,
            Message::SetTab,
        ),
    ]
    // The tabs' 44 px hit area already rises ~12 px above their text, which makes up
    // most of the reference's 20 px gap.
    .spacing(SP8);

    let content: Element<'_, Message> = match app.tab {
        Tab::NowPlaying => crate::now_playing::view(app, d, content_width),
        Tab::Eq if d.caps.supports(wiim_proto::SettingType::Eq) => {
            crate::eq::view(app, d, content_width)
        }
        Tab::Eq => widget::note("This room has no sound settings."),
        Tab::Library => crate::library::view(app),
        Tab::Settings => crate::settings::view(app, d, content_width),
        Tab::Rooms => crate::rooms::view(app, content_width),
    };
    page(column![header, content].spacing(SECTION_GAP))
}
