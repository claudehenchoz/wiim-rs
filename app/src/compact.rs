//! Compact remote (`design/screens/Compact.dc.html`): what a 380 × 680 window shows. It has
//! a room picker, small cover art with the track and its position, the volume dial,
//! transport and preset keys. Any window narrower than `dim::COMPACT_MAX` shows it.

use crate::app::{App, Device, Message};
use crate::theme::icon::Icon;
use crate::theme::tokens::{SP4, SP8, SP12, SP16, SP24, SP28, dim};
use crate::theme::{button as btn, container as cont, text as tx, widget};
use iced::widget::{Space, button, column, container, image, pick_list, progress_bar, row, space};
use iced::{Alignment, ContentFit, Element, Fill, Length, Padding};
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
        None => container(
            tx::body(if app.discovering {
                "Looking for rooms…"
            } else {
                "No rooms found."
            })
            .style(tx::muted),
        )
        .center(Fill)
        .into(),
    };
    container(body)
        .padding(SP24)
        .width(Fill)
        .height(Fill)
        .style(cont::ground)
        .into()
}

fn remote<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    column![
        header(app, d),
        track(app, d),
        dial(app, d),
        transport(d),
        presets(d)
    ]
    .spacing(SP24)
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
                    size: Some(crate::theme::icon::TINY.into()),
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

/// "04:12".
fn clock(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn track<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let cover: Element<'a, Message> = match d.art_url.as_ref().and_then(|u| app.art_cache.get(u)) {
        Some(h) => image(h.clone())
            .width(dim::COMPACT_COVER)
            .height(dim::COMPACT_COVER)
            .content_fit(ContentFit::Cover)
            .border_radius(crate::theme::tokens::RADIUS.fader)
            .into(),
        None => container(
            container(Space::new())
                .width(dim::COMPACT_DISC)
                .height(dim::COMPACT_DISC)
                .style(cont::cover_disc),
        )
        .center(dim::COMPACT_COVER)
        .style(cont::cover)
        .into(),
    };

    let Some(p) = d.player.as_ref() else {
        return row![cover, tx::body("Connecting…").style(tx::muted)]
            .spacing(SP16)
            .align_y(Alignment::Center)
            .into();
    };
    let idle = p.state() == PlaybackState::Stopped;
    let clean = |s: &str| {
        let t = s.trim();
        if matches!(
            t.to_ascii_lowercase().as_str(),
            "unknown" | "unknow" | "un_known" | "none"
        ) {
            String::new()
        } else {
            t.to_string()
        }
    };
    let title = clean(&p.title);
    let title = if title.is_empty() || idle {
        p.source().label().into_owned()
    } else {
        title
    };
    let sub: Vec<String> = [clean(&p.artist), clean(&p.album)]
        .into_iter()
        .filter(|s| !s.is_empty() && !idle)
        .collect();
    let info = row![
        cover,
        column![
            tx::heading(title),
            tx::control(if idle {
                "Nothing playing".to_string()
            } else {
                sub.join(" · ")
            })
            .style(tx::muted),
        ]
        .spacing(SP4)
    ]
    .spacing(SP16)
    .align_y(Alignment::Center);

    let mut col = column![info].spacing(SP12);
    let total = p.totlen.unwrap_or(0).max(0) as u32 / 1000;
    let pos = (p.curpos.unwrap_or(0).max(0) as u32 / 1000).min(total);
    if !idle && total > 0 {
        col = col.push(
            row![
                tx::caption(clock(pos)),
                progress_bar(0.0..=total as f32, pos as f32)
                    .girth(dim::RAIL)
                    .style(crate::theme::progress::thin),
                tx::caption(format!("\u{2212}{}", clock(total - pos))),
            ]
            .spacing(SP12)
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
        && !d.is_slave();
    let enabled = |m: Message| live.then_some(m);
    container(
        row![
            widget::icon_button(Icon::SkipBack, enabled(Message::Send(Command::Previous))),
            widget::play_button_sized(
                d.is_playing(),
                dim::PLAY_COMPACT,
                enabled(Message::TogglePlay)
            ),
            widget::icon_button(Icon::SkipForward, enabled(Message::Send(Command::Next))),
        ]
        .spacing(SP28)
        .align_y(Alignment::Center),
    )
    .center_x(Fill)
    .into()
}

/// Preset keys 1–6, spread across the width.
fn presets(d: &Device) -> Element<'_, Message> {
    let keys: Vec<_> = d.presets.iter().filter(|p| !p.name.is_empty()).collect();
    if keys.is_empty() {
        return Space::new().into();
    }
    let mut r = row![].width(Fill).align_y(Alignment::Center);
    for (i, p) in keys.into_iter().take(6).enumerate() {
        if i > 0 {
            r = r.push(space::horizontal());
        }
        let n = p.number.unwrap_or(0).clamp(1, 12) as u8;
        r = r.push(
            button(
                container(tx::control(n.to_string()).font(crate::theme::INTER_MEDIUM))
                    .center(Length::Fill),
            )
            .width(crate::theme::tokens::HIT)
            .height(crate::theme::tokens::HIT)
            .padding(0)
            .style(btn::key)
            .on_press(Message::Send(Command::PlayPreset(n))),
        );
    }
    r.into()
}
