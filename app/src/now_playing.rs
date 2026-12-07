//! Now playing (`design/screens/Main.dc.html`): cover art and track, seek bar, transport,
//! volume, then input, presets and sleep. Up next sits on the right, or below the player
//! when the window is narrow.

use crate::app::{App, Device, Message, input_of};
use crate::fmt;
use crate::theme::icon::Icon;
use crate::theme::tokens::{
    BORDER, RADIUS, SECTION_GAP, SP4, SP8, SP16, SP20, SP28, SP32, SP40, dim,
};
use crate::theme::{
    button as btn, container as cont, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::text::Wrapping;
use iced::widget::tooltip::Position;
use iced::widget::{Space, column, container, image, mouse_area, row, rule, slider, space, stack};
use iced::{Alignment, ContentFit, Element, Length, Padding, mouse};
use wiim_proto::{Command, LoopMode, PlaySource, PlaybackState, PlayerStatus};

/// Player : Up next width ratio in the reference (594 : 347 px).
const PLAYER_SHARE: u16 = 12;
const QUEUE_SHARE: u16 = 7;

/// A title longer than this is set in the room-name size, so it wraps to fewer lines.
const LONG_TITLE: usize = 28;

pub fn view<'a>(app: &'a App, d: &'a Device, width: f32) -> Element<'a, Message> {
    let queue = crate::queue::up_next(app, d);
    let side_by_side = queue.is_some() && width >= dim::PLAYER_MIN + dim::QUEUE_MIN + SP40;
    let player_width = if side_by_side {
        (width - SP40) * f32::from(PLAYER_SHARE) / f32::from(PLAYER_SHARE + QUEUE_SHARE)
    } else {
        width
    };

    let mut player = column![].spacing(SECTION_GAP);
    if let Some(note) = notice(app, d) {
        player = player.push(note);
    }
    player = player
        .push(track(app, d, width, player_width))
        .push(seek(app, d))
        .push(transport(d))
        .push(volume(app, d))
        .push(rule::horizontal(BORDER).style(rl::line))
        .push(controls(d, player_width));

    let Some(queue) = queue else {
        return player.into();
    };
    if side_by_side {
        row![
            player.width(Length::FillPortion(PLAYER_SHARE)),
            container(queue).width(Length::FillPortion(QUEUE_SHARE)),
        ]
        .spacing(SP40)
        .align_y(Alignment::Start)
        .into()
    } else {
        column![player, queue].spacing(SECTION_GAP).into()
    }
}

/// One-line notice for a room that can't be reached or follows another room.
fn notice<'a>(app: &'a App, d: &'a Device) -> Option<Element<'a, Message>> {
    if d.is_offline() {
        return Some(widget::note_with_action(
            "Can't reach this room.",
            "Retry",
            Message::Select(d.id()),
        ));
    }
    follower_note(app, d)
}

/// "Playing with Kitchen. Control playback there." with a way to the leader: shown wherever
/// a follower room can't act for itself.
pub(crate) fn follower_note<'a>(app: &'a App, d: &'a Device) -> Option<Element<'a, Message>> {
    let leader = app.master_of(d)?;
    Some(widget::note_with_action(
        format!("Playing with {}. Control playback there.", leader.name()),
        "Open leader",
        Message::Select(leader.id()),
    ))
}

/// The room can be controlled: it answers and doesn't follow another room.
fn controllable(d: &Device) -> bool {
    !d.is_offline() && !d.is_slave()
}

/// Firmware placeholders ("Unknown", "unknow", "un_known") mean "no value".
pub(crate) fn clean(s: &str) -> &str {
    let t = s.trim();
    match t.to_ascii_lowercase().as_str() {
        "unknown" | "unknow" | "un_known" | "none" => "",
        _ => t,
    }
}

pub(crate) fn is_idle(p: &PlayerStatus) -> bool {
    matches!(p.source(), PlaySource::Idle) || p.state() == PlaybackState::Stopped
}

/// "WI-FI · 44.1 KHZ / 16 BIT" (a label, so uppercased by `text::label`).
fn format_line(d: &Device, p: &PlayerStatus) -> String {
    let mut s = input_of(p).label().into_owned();
    if let Some(m) = &d.meta {
        let rate = m.sample_rate.parse::<f32>().ok().filter(|r| *r > 0.0);
        let bits = m.bit_depth.parse::<u32>().ok().filter(|b| *b > 0);
        let khz = rate.map(|r| {
            let k = r / 1000.0;
            if k.fract() == 0.0 {
                format!("{k:.0} kHz")
            } else {
                format!("{k:.1} kHz")
            }
        });
        match (khz, bits) {
            (Some(k), Some(b)) => s.push_str(&format!(" · {k} / {b} bit")),
            (Some(k), None) => s.push_str(&format!(" · {k}")),
            _ => {}
        }
    }
    s
}

/// Cover art at `size` px: the cover fades in over the one before it, which stays until
/// the new one has loaded. With no art, a disc with a hub.
pub(crate) fn cover<'a>(app: &App, d: &'a Device, size: f32, disc: f32) -> Element<'a, Message> {
    let art = |h: &image::Handle, opacity: f32| {
        image(h.clone())
            .width(size)
            .height(size)
            .content_fit(ContentFit::Cover)
            .border_radius(RADIUS.fader)
            .opacity(opacity)
    };
    match (&d.cover, &d.prev_cover) {
        (Some(new), Some(old)) => stack![art(old, 1.0), art(new, d.cover_opacity(app.now))].into(),
        (Some(new), None) => {
            stack![empty_cover(size, disc), art(new, d.cover_opacity(app.now))].into()
        }
        (None, _) => empty_cover(size, disc),
    }
}

fn empty_cover<'a>(size: f32, disc: f32) -> Element<'a, Message> {
    // The hub keeps the reference's proportion to the disc.
    let hub = disc * dim::COVER_HUB / dim::COVER_DISC;
    let hub = container(Space::new())
        .width(hub)
        .height(hub)
        .style(cont::cover_hub);
    let disc = container(hub).center(disc).style(cont::cover_disc);
    container(disc).center(size).style(cont::cover).into()
}

fn track<'a>(app: &'a App, d: &'a Device, width: f32, player_width: f32) -> Element<'a, Message> {
    // The title: Display size, or the smaller Title size when it is long or space is short.
    let stacked = player_width < dim::TRACK_STACK;
    let headline = |s: String| {
        let small = stacked || s.chars().count() > LONG_TITLE;
        let t = if small { tx::title(s) } else { tx::display(s) };
        container(t.wrapping(Wrapping::WordOrGlyph)).padding(Padding {
            top: SP8,
            ..Padding::ZERO
        })
    };
    let mut info = column![].spacing(SP4).width(Length::Fill);
    match d.player.as_ref() {
        Some(p) if !is_idle(p) || !clean(&p.title).is_empty() => {
            info = info.push(tx::label(&format_line(d, p)));
            let title = clean(&p.title);
            info = info.push(headline(if title.is_empty() {
                input_of(p).label().into_owned()
            } else {
                title.to_string()
            }));
            let artist = clean(&p.artist);
            if !artist.is_empty() {
                info =
                    info.push(tx::subheading(artist.to_string()).wrapping(Wrapping::WordOrGlyph));
            }
            let album = clean(&p.album);
            if !album.is_empty() {
                info = info.push(
                    tx::body(album.to_string())
                        .style(tx::muted)
                        .wrapping(Wrapping::WordOrGlyph),
                );
            }
        }
        // Nothing playing: the source name as the title.
        Some(p) => {
            info = info.push(tx::label("Nothing playing"));
            info = info.push(headline(input_of(p).label().into_owned()));
        }
        None => {
            info = info.push(tx::body("Connecting…").style(tx::muted));
        }
    }
    let size = if width >= dim::COVER_LARGE_FROM && !stacked {
        dim::COVER_LARGE
    } else {
        dim::COVER
    };
    let art = cover(app, d, size, size * dim::COVER_DISC / dim::COVER);
    if stacked {
        column![art, info].spacing(SP20).into()
    } else {
        row![
            art,
            container(info).padding(Padding {
                bottom: SP4,
                ..Padding::ZERO
            })
        ]
        .spacing(SP32)
        .align_y(Alignment::End)
        .into()
    }
}

fn seek<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(p) = d.player.as_ref().filter(|p| !is_idle(p)) else {
        return Space::new().into();
    };
    let total = p.totlen.unwrap_or(0) as f32 / 1000.0;
    let pos = app.seek_drag.unwrap_or(d.position(app.now));
    if total <= 0.0 {
        // Live streams have no length: show elapsed time only.
        return widget::number_start(tx::small(fmt::clock(pos as u32)), dim::NUMBER * 2.0);
    }
    let pos = pos.min(total);
    let bar: Element<'a, Message> = if controllable(d) {
        slider(0.0..=total, pos, Message::SeekDrag)
            .step(1.0_f32)
            .on_release(Message::SeekRelease)
            .style(sl::seek)
            .into()
    } else {
        // A follower shows its leader's position but can't move it.
        iced::widget::progress_bar(0.0..=total, pos)
            .girth(dim::RAIL)
            .style(crate::theme::progress::thin)
            .into()
    };
    column![
        container(bar).center_y(dim::VOLUME_HANDLE),
        row![
            widget::number_start(tx::small(fmt::clock(pos as u32)), dim::NUMBER * 2.0),
            space::horizontal(),
            widget::number(
                tx::small(fmt::remaining((total - pos) as u32)),
                dim::NUMBER * 2.0
            ),
        ],
    ]
    .spacing(SP4)
    .into()
}

fn transport(d: &Device) -> Element<'_, Message> {
    let p = d.player.as_ref();
    // Members follow their leader; idle rooms have nothing to control.
    let live = p.is_some_and(|p| !is_idle(p)) && controllable(d);
    let enabled = |m: Message| live.then_some(m);
    let mode = LoopMode::from_code(p.and_then(|p| p.loop_mode).unwrap_or(4));
    let repeat_icon = match mode {
        LoopMode::RepeatOne | LoopMode::ShuffleRepeatOne => Icon::RepeatOne,
        _ => Icon::Repeat,
    };
    let repeat_on = !matches!(mode, LoopMode::Sequential | LoopMode::Shuffle);
    let repeat_tip = match mode {
        LoopMode::RepeatOne | LoopMode::ShuffleRepeatOne => "Repeat: this track",
        _ if repeat_on => "Repeat: all",
        _ => "Repeat: off",
    };
    fn tip<'a>(e: Element<'a, Message>, label: &'static str) -> Element<'a, Message> {
        widget::tip(e, label, Position::Top)
    }
    let row = row![
        tip(
            widget::icon_toggle(
                Icon::Shuffle,
                mode.is_shuffle(),
                enabled(Message::ToggleShuffle)
            ),
            if mode.is_shuffle() {
                "Shuffle: on"
            } else {
                "Shuffle: off"
            }
        ),
        tip(
            widget::icon_button(Icon::SkipBack, enabled(Message::Send(Command::Previous))),
            "Previous (Ctrl+Left)"
        ),
        tip(
            widget::play_button(d.is_playing(), enabled(Message::TogglePlay)),
            if d.is_playing() {
                "Pause (Space)"
            } else {
                "Play (Space)"
            }
        ),
        tip(
            widget::icon_button(Icon::SkipForward, enabled(Message::Send(Command::Next))),
            "Next (Ctrl+Right)"
        ),
        tip(
            widget::icon_toggle(repeat_icon, repeat_on, enabled(Message::CycleRepeat)),
            repeat_tip
        ),
    ]
    .spacing(SP20)
    .align_y(Alignment::Center);
    container(row).center_x(Length::Fill).into()
}

fn volume<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(p) = d.player.as_ref() else {
        return Space::new().into();
    };
    let vol = app.volume_drag.unwrap_or(p.volume());
    // The wheel changes the volume over the slider, as it does over the dial.
    let slider = mouse_area(
        column![
            slider(0..=100u8, vol, Message::VolumeDrag)
                .on_release(Message::VolumeRelease)
                .style(sl::volume),
            widget::ticks(),
        ]
        .spacing(SP4),
    )
    .on_scroll(|delta| {
        Message::VolumeWheel(match delta {
            mouse::ScrollDelta::Lines { y, .. } => y,
            mouse::ScrollDelta::Pixels { y, .. } => y / SP40,
        })
    });
    row![
        widget::tip(
            widget::icon_button(
                if p.is_muted() {
                    Icon::Muted
                } else {
                    Icon::Volume
                },
                (!d.is_offline()).then_some(Message::ToggleMute)
            ),
            if p.is_muted() {
                "Unmute (M)"
            } else {
                "Mute (M)"
            },
            Position::Top,
        ),
        slider,
        widget::number(tx::value(vol.to_string()), dim::NUMBER),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center)
    .into()
}

fn section<'a>(title: &str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![tx::label(title), body.into()].spacing(SP8).into()
}

fn controls(d: &Device, width: f32) -> Element<'_, Message> {
    let mut r = row![].spacing(SP40);
    let live = controllable(d);

    // Input: only the inputs this model has. A drop-down when the segments don't fit.
    if !d.inputs.is_empty() {
        let options: Vec<(PlaySource, String)> = d
            .inputs
            .iter()
            .map(|s| (*s, s.label().into_owned()))
            .collect();
        let options: Vec<(PlaySource, &str)> =
            options.iter().map(|(s, l)| (*s, l.as_str())).collect();
        r = r.push(section(
            "Input",
            widget::choice(&options, d.input(), Message::SelectInput, width),
        ));
    }

    // Presets: numbered keys; the preset name shows on hover.
    let presets: Vec<_> = d.presets.iter().filter(|p| !p.name.is_empty()).collect();
    if !presets.is_empty() {
        let mut keys = row![].spacing(SP8);
        for p in presets {
            let n = p.number.unwrap_or(0).clamp(1, 12) as u8;
            keys = keys.push(widget::tip(
                widget::key(
                    n.to_string(),
                    live.then_some(Message::Send(Command::PlayPreset(n))),
                ),
                p.name.clone(),
                Position::Bottom,
            ));
        }
        r = r.push(section("Presets", keys.wrap().vertical_spacing(SP8)));
    }

    // Sleep timer: each press steps Off → 15 → 30 → 45 → 60 → 90 min → Off.
    let sleep = match d.sleep {
        Some(s) if s > 0 => format!("{} min", s.div_ceil(60)),
        _ => "Off".to_string(),
    };
    r = r.push(section(
        "Sleep",
        widget::tip(
            widget::action_icon(
                Icon::Sleep,
                sleep,
                btn::secondary,
                (!d.is_offline()).then_some(Message::CycleSleep),
            ),
            "Stop playing after this long",
            Position::Bottom,
        ),
    ));

    r.wrap().vertical_spacing(SP28).into()
}
