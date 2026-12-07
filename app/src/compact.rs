//! Compact remote (`design/screens/Compact.dc.html`): what a 380 × 680 window shows. It has
//! a room picker, small cover art with the track and its position, the volume dial,
//! transport and preset keys. Any window narrower than `dim::COMPACT_MAX` shows it.

use crate::app::{App, Device, Message};
use crate::fmt;
use crate::now_playing::clean;
use crate::theme::icon::Icon;
use crate::theme::tokens::{SP4, SP8, SP12, SP16, SP24, SP28, dim};
use crate::theme::{container as cont, text as tx, widget};
use iced::widget::tooltip::Position;
use iced::widget::{Space, column, container, pick_list, progress_bar, row, scrollable, space};
use iced::{Alignment, Element, Fill, Padding};
use wiim_proto::{Command, PlaybackState};

/// A room in the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Room {
    id: String,
    name: String,
}

impl std::fmt::Display for Room {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let body: Element<'_, Message> = match app.selected_device() {
        Some(d) => remote(app, d),
        None => container(if app.discovering {
            widget::note("Searching for rooms…")
        } else {
            widget::note_with_action("No rooms found.", "Search again", Message::Rescan)
        })
        .center(Fill)
        .into(),
    };
    container(body)
        .width(Fill)
        .height(Fill)
        .style(cont::ground)
        .into()
}

/// The remote scrolls when the window is too short to show it all.
fn remote<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let mut col = column![header(app, d)].spacing(SP24);
    if d.is_offline() {
        col = col.push(widget::note_with_action(
            "Can't reach this room.",
            "Retry",
            Message::Select(d.id()),
        ));
    }
    col = col
        .push(track(app, d))
        .push(dial(app, d))
        .push(transport(d))
        .push(presets(d));
    scrollable(container(col).padding(SP24).width(Fill))
        .height(Fill)
        .style(crate::theme::scrollable::thin)
        .into()
}

/// The room picker, and who the room plays with ("+ Kitchen", "with Living room").
fn header<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let rooms: Vec<Room> = crate::view::rooms_in_order(app)
        .into_iter()
        .map(|r| Room {
            id: r.id(),
            name: r.name().to_string(),
        })
        .collect();
    let current = rooms.iter().find(|r| r.id == d.id()).cloned();
    let playing = app.master_of(d).map_or(d.is_playing(), Device::is_playing);
    let picker = row![
        widget::room_dot(playing),
        pick_list(rooms, current, |r: Room| Message::Select(r.id))
            .font(crate::theme::INTER_SEMIBOLD)
            .text_size(crate::theme::tokens::size::BRAND)
            .padding(Padding::from([SP8, SP8]))
            .style(crate::theme::pick_list::bare)
            .menu_style(crate::theme::pick_list::menu)
            .handle(iced::widget::pick_list::Handle::Static(
                iced::widget::pick_list::Icon {
                    font: crate::theme::icon::LUCIDE,
                    code_point: Icon::ChevronDown.codepoint(),
                    size: Some(crate::theme::icon::SMALL.into()),
                    line_height: iced::widget::text::LineHeight::Relative(1.0),
                    shaping: iced::widget::text::Shaping::Basic,
                },
            )),
    ]
    .spacing(SP4)
    .align_y(Alignment::Center);

    let with = match app.master_of(d) {
        Some(m) => format!("with {}", m.name()),
        None => app
            .members_of(d)
            .map(|m| format!("+ {}", m.name()))
            .collect::<Vec<_>>()
            .join(" "),
    };
    row![picker, space::horizontal(), tx::small(with)]
        .height(crate::theme::tokens::HIT)
        .align_y(Alignment::Center)
        .into()
}

fn track<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let cover = crate::now_playing::cover(app, d, dim::COMPACT_COVER, dim::COMPACT_DISC);

    let Some(p) = d.player.as_ref() else {
        return row![cover, tx::body("Connecting…").style(tx::muted)]
            .spacing(SP16)
            .align_y(Alignment::Center)
            .into();
    };
    let idle = p.state() == PlaybackState::Stopped;
    let title = clean(&p.title);
    let title = if title.is_empty() || idle {
        p.source().label().into_owned()
    } else {
        title.to_string()
    };
    let sub: Vec<&str> = [clean(&p.artist), clean(&p.album)]
        .into_iter()
        .filter(|s| !s.is_empty() && !idle)
        .collect();
    let info = row![
        cover,
        column![
            widget::one_line(tx::heading(title)),
            widget::one_line(
                tx::control(if idle {
                    "Nothing playing".to_string()
                } else {
                    sub.join(" · ")
                })
                .style(tx::muted)
            ),
        ]
        .spacing(SP4)
        .width(Fill)
    ]
    .spacing(SP16)
    .align_y(Alignment::Center);

    let mut col = column![info].spacing(SP12);
    let total = p.totlen.unwrap_or(0).max(0) as u32 / 1000;
    let pos = (d.position(app.now) as u32).min(total);
    if !idle && total > 0 {
        col = col.push(
            row![
                widget::number_start(tx::caption(fmt::clock(pos)), dim::NUMBER),
                progress_bar(0.0..=total as f32, pos as f32)
                    .girth(dim::RAIL)
                    .style(crate::theme::progress::thin),
                widget::number(tx::caption(fmt::remaining(total - pos)), dim::NUMBER),
            ]
            .spacing(SP8)
            .align_y(Alignment::Center),
        );
    }
    col.into()
}

/// The volume dial with the value and "VOLUME" in its knob.
fn dial<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(p) = d.player.as_ref() else {
        return Space::new().into();
    };
    let v = app.volume_drag.unwrap_or(p.volume());
    container(widget::volume_dial(v, Message::VolumeDrag))
        .center_x(Fill)
        .into()
}

fn transport(d: &Device) -> Element<'_, Message> {
    let live = d
        .player
        .as_ref()
        .is_some_and(|p| p.state() != PlaybackState::Stopped)
        && !d.is_slave()
        && !d.is_offline();
    let enabled = |m: Message| live.then_some(m);
    container(
        row![
            widget::tip(
                widget::icon_button(Icon::SkipBack, enabled(Message::Send(Command::Previous))),
                "Previous (Ctrl+Left)",
                Position::Top,
            ),
            widget::tip(
                widget::play_button_sized(
                    d.is_playing(),
                    dim::PLAY_COMPACT,
                    enabled(Message::TogglePlay)
                ),
                if d.is_playing() {
                    "Pause (Space)"
                } else {
                    "Play (Space)"
                },
                Position::Top,
            ),
            widget::tip(
                widget::icon_button(Icon::SkipForward, enabled(Message::Send(Command::Next))),
                "Next (Ctrl+Right)",
                Position::Top,
            ),
        ]
        .spacing(SP28)
        .align_y(Alignment::Center),
    )
    .center_x(Fill)
    .into()
}

/// Preset keys 1–6, spread across the width. The preset name shows on hover.
fn presets(d: &Device) -> Element<'_, Message> {
    let keys: Vec<_> = d.presets.iter().filter(|p| !p.name.is_empty()).collect();
    if keys.is_empty() {
        return Space::new().into();
    }
    let live = !d.is_slave() && !d.is_offline();
    let mut r = row![].width(Fill).align_y(Alignment::Center);
    for (i, p) in keys.into_iter().take(6).enumerate() {
        if i > 0 {
            r = r.push(space::horizontal());
        }
        let n = p.number.unwrap_or(0).clamp(1, 12) as u8;
        r = r.push(widget::tip(
            widget::key(
                n.to_string(),
                live.then_some(Message::Send(Command::PlayPreset(n))),
            ),
            p.name.clone(),
            Position::Top,
        ));
    }
    r.into()
}
