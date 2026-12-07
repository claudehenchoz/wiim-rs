//! The window shell: sidebar (rooms), room header with tabs, and the page for the active
//! tab. Now playing lives in `now_playing.rs`.

use crate::app::{App, Device, Message, Tab};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{
    BORDER, HIT, SECTION_GAP, SP4, SP8, SP12, SP16, SP24, WINDOW_PAD_TOP, WINDOW_PAD_X, dim,
};
use crate::theme::{button as btn, container as cont, rule as rl, text as tx, widget};
use iced::widget::{
    button, column, container, pick_list, responsive, row, rule, scrollable, slider, space, text,
    text_input,
};
use iced::{Alignment, Element, Fill, Length, Padding};
use wiim_proto::{Channel, Command, PlaybackState};

pub fn view(app: &App) -> Element<'_, Message> {
    if let Some(g) = &app.gallery {
        return crate::gallery::view(g).map(Message::Gallery);
    }
    responsive(move |size| {
        let narrow = size.width < dim::NARROW;
        let body: Element<'_, Message> = if narrow {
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
        let mut root = column![body];
        if let Some(s) = &app.status_line {
            root = root.push(rule::horizontal(BORDER).style(rl::line));
            root = root.push(
                container(tx::small(s.as_str()))
                    .padding(Padding::from([SP8, SP16]))
                    .width(Fill),
            );
        }
        container(root)
            .width(Fill)
            .height(Fill)
            .style(cont::ground)
            .into()
    })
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
fn rooms_in_order(app: &App) -> Vec<&Device> {
    let mut out = Vec::new();
    for d in app.devices.iter().filter(|d| app.master_of(d).is_none()) {
        out.push(d);
        out.extend(app.members_of(d));
    }
    out
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let count = if app.discovering {
        "Searching…".to_string()
    } else {
        format!("{} found", app.devices.len())
    };
    let header = row![tx::brand("wiim-rs"), space::horizontal(), tx::small(count)]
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
                        tx::body_medium(d.name().to_string()),
                        tx::small(format!("{} · {}", d.product, room_state(app, d))),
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
    let group = quiet(Icon::Link, "Group rooms", Message::SetTab(Tab::Rooms));

    let mut bottom = column![].spacing(SP8);
    if app.adding_device {
        bottom = bottom.push(
            column![
                text_input("192.168.1.20", &app.manual_ip)
                    .on_input(Message::ManualIpChanged)
                    .on_submit(Message::AddManual)
                    .size(crate::theme::tokens::size::CONTROL)
                    .padding(SP12)
                    .style(crate::theme::text_input::field),
                row![
                    widget::action("Add", btn::secondary, Some(Message::AddManual)),
                    widget::action(
                        "Search again",
                        btn::quiet,
                        (!app.discovering).then_some(Message::Rescan)
                    ),
                ]
                .spacing(SP8),
            ]
            .spacing(SP8),
        );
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

/// Narrow windows: the rooms become a row of buttons at the top.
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
            .style(btn::row(selected))
            .on_press(Message::Select(d.id())),
        );
    }
    r = r.push(widget::icon_button(
        Icon::Link,
        Some(Message::SetTab(Tab::Rooms)),
    ));
    column![
        container(
            scrollable(r)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::default()
                ))
                .style(crate::theme::scrollable::thin)
        )
        .padding(Padding::from([SP12, SP16])),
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

fn main_pane(app: &App, width: f32) -> Element<'_, Message> {
    let Some(d) = app.selected_device() else {
        let msg = if app.discovering {
            "Looking for rooms on this network…"
        } else {
            "No room selected. Add a device by IP if yours isn't listed."
        };
        return container(tx::body(msg).style(tx::muted))
            .center(Fill)
            .into();
    };
    let header = column![
        row![
            column![
                tx::title(if app.tab == Tab::Rooms {
                    "Group rooms".to_string()
                } else {
                    d.name().to_string()
                }),
                tx::body(room_subtitle(app, d)).style(tx::muted),
            ]
            .spacing(SP4),
            space::horizontal(),
            tx::small(d.found.ip.to_string()),
        ]
        .align_y(Alignment::End),
        widget::tabs(
            &[
                (Tab::NowPlaying, "Now playing"),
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

    let content_width = width - 2.0 * WINDOW_PAD_X;
    let content: Element<'_, Message> = match app.tab {
        Tab::NowPlaying => crate::now_playing::view(app, d, content_width),
        Tab::Eq if d.caps.supports(wiim_proto::SettingType::Eq) => crate::eq::view(app, d),
        Tab::Eq => tx::body("This room has no sound settings.")
            .style(tx::muted)
            .into(),
        Tab::Settings => crate::settings::view(app, d, content_width),
        Tab::Rooms => column![multiroom(app, d), device_info(d)]
            .spacing(SP24)
            .into(),
    };
    scrollable(
        column![header, content]
            .spacing(SECTION_GAP)
            .padding(Padding {
                top: WINDOW_PAD_TOP,
                right: WINDOW_PAD_X,
                bottom: WINDOW_PAD_X,
                left: WINDOW_PAD_X,
            }),
    )
    .width(Fill)
    .height(Fill)
    .style(crate::theme::scrollable::thin)
    .into()
}

fn device_info(d: &Device) -> Element<'_, Message> {
    let s = &d.found.status;
    let line = |k: &'static str, v: String| {
        row![
            text(k).size(12).width(Length::Fixed(110.0)),
            text(v).size(12)
        ]
    };
    let mut col = column![text("Device").size(18)].spacing(4);
    col = col.push(line("Model", d.product.clone()));
    col = col.push(line("IP address", d.found.ip.to_string()));
    col = col.push(line("Firmware", s.firmware.clone()));
    col = col.push(line("Connection", s.connection_summary()));
    col = col.push(line("UUID", s.uuid.clone()));
    let supported: Vec<_> = [
        ("EQ", wiim_proto::SettingType::Eq),
        ("Room correction", wiim_proto::SettingType::RoomCorrection),
        ("Audio output", wiim_proto::SettingType::AudioOutput),
        ("Audio input", wiim_proto::SettingType::AudioInput),
        ("Subwoofer", wiim_proto::SettingType::Subwoofer),
        ("Stereo pair", wiim_proto::SettingType::StereoPairSetup),
        ("Status light", wiim_proto::SettingType::StatusLight),
        ("Screen", wiim_proto::SettingType::ScreenSettings),
        ("12V trigger", wiim_proto::SettingType::Trigger),
    ]
    .into_iter()
    .filter(|(_, t)| d.caps.supports(*t))
    .map(|(n, _)| n)
    .collect();
    col = col.push(line("Capabilities", supported.join(", ")));
    container(col)
        .padding(16)
        .width(Fill)
        .style(container::rounded_box)
        .into()
}

fn multiroom<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let heading = text("Multiroom").size(18);

    // A member: show its leader and offer to leave.
    if d.is_slave() {
        let leader = app.master_of(d);
        let name = leader
            .map(|m| m.name().to_string())
            .unwrap_or_else(|| d.found.status.master_ip.clone());
        let mut actions = row![
            button(text("Leave group").size(13))
                .on_press(Message::SendTo(d.found.ip, Command::LeaveGroup))
                .style(button::danger)
        ]
        .spacing(8);
        if let Some(m) = leader {
            actions = actions.push(
                button(text(format!("Open {}", m.name())).size(13))
                    .on_press(Message::Select(m.id()))
                    .style(button::secondary),
            );
        }
        return column![
            heading,
            text(format!(
                "Playing in sync with {name}. Control playback from the group leader."
            ))
            .size(13),
            actions
        ]
        .spacing(10)
        .into();
    }

    let mut col = column![heading].spacing(10);

    if !d.slaves.is_empty() {
        let leader_vol = d.player.as_ref().map(|p| p.volume()).unwrap_or(0);
        let gv = app.group_volume_drag.unwrap_or(leader_vol);
        col = col.push(
            row![
                text("Group volume").size(13).width(Length::Fixed(110.0)),
                slider(0..=100u8, gv, Message::GroupVolumeDrag)
                    .on_release(Message::GroupVolumeRelease)
                    .width(260),
                text(format!("{gv}")).size(13),
                space::horizontal(),
                button(text("Ungroup all").size(13))
                    .on_press(Message::SendTo(d.found.ip, Command::Ungroup))
                    .style(button::danger),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        for s in &d.slaves {
            let Some(ip) = s.ip_addr() else { continue };
            let vol = match app.member_volume_drag {
                Some((dip, v)) if dip == ip => v,
                _ => s.volume(),
            };
            let name = app
                .devices
                .iter()
                .find(|x| x.uuid().eq_ignore_ascii_case(&s.uuid))
                .map(|x| x.name().to_string())
                .unwrap_or_else(|| s.name.clone());
            col = col.push(
                row![
                    text(name).size(13).width(Length::Fixed(110.0)),
                    slider(0..=100u8, vol, move |v| Message::MemberVolumeDrag(ip, v))
                        .on_release(Message::MemberVolumeRelease)
                        .width(260),
                    text(format!("{vol}")).size(13).width(28),
                    button(text(if s.is_muted() { "Unmute" } else { "Mute" }).size(12))
                        .on_press(Message::SendTo(
                            d.found.ip,
                            Command::SlaveMute(ip, !s.is_muted())
                        ))
                        .style(button::secondary),
                    pick_list(Channel::ALL, Some(s.channel()), move |c| {
                        Message::SendTo(d.found.ip, Command::SlaveChannel(ip, c))
                    })
                    .text_size(12),
                    button(text("Remove").size(12))
                        .on_press(Message::SendTo(d.found.ip, Command::SlaveKickout(ip)))
                        .style(button::secondary),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
    }

    // Standalone devices that could join this one.
    let candidates: Vec<&Device> = app
        .devices
        .iter()
        .filter(|o| o.id() != d.id() && !o.is_slave())
        .filter(|o| {
            !d.slaves
                .iter()
                .any(|s| s.uuid.eq_ignore_ascii_case(o.uuid()))
        })
        .collect();
    if !candidates.is_empty() {
        let buttons = candidates.into_iter().fold(row![].spacing(8), |r, o| {
            r.push(
                button(text(format!("+ {}", o.name())).size(13))
                    .on_press(Message::AddToGroup(o.id()))
                    .style(button::secondary),
            )
        });
        col = col.push(
            row![
                text("Add speaker").size(13).width(Length::Fixed(110.0)),
                buttons.wrap()
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    } else if d.slaves.is_empty() {
        col = col.push(text("No other devices available to group with.").size(13));
    }

    if !d.name_groups.is_empty() {
        let saved = d.name_groups.iter().fold(row![].spacing(8), |r, g| {
            r.push(
                button(text(g.group_name.clone()).size(13))
                    .on_press(Message::SendTo(
                        d.found.ip,
                        Command::SetCurrentNameGroup(g.group_id.clone()),
                    ))
                    .style(button::secondary),
            )
        });
        col = col.push(
            row![
                text("Saved groups").size(13).width(Length::Fixed(110.0)),
                saved.wrap()
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }

    container(col)
        .padding(16)
        .width(Fill)
        .style(container::rounded_box)
        .into()
}
