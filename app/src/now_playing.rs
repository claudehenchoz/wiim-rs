//! Now playing (`design/screens/Main.dc.html`): cover art and track, seek bar, transport,
//! volume, then input, presets and sleep. Up next sits on the right, or below the player
//! when the window is narrow.

use crate::app::{App, Device, Message, QueueItem};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{HIT, SECTION_GAP, SP4, SP8, SP12, SP16, SP20, SP28, SP32, SP40, dim};
use crate::theme::{
    button as btn, container as cont, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::tooltip::Position;
use iced::widget::{Space, button, column, container, image, row, rule, slider, space, tooltip};
use iced::{Alignment, ContentFit, Element, Length, Padding};
use wiim_proto::{Command, LoopMode, PlaySource, PlaybackState, PlayerStatus};

/// Player : Up next width ratio in the reference (594 : 347 px).
const PLAYER_SHARE: u16 = 12;
const QUEUE_SHARE: u16 = 7;

pub fn view<'a>(app: &'a App, d: &'a Device, width: f32) -> Element<'a, Message> {
    let mut player = column![].spacing(SECTION_GAP);
    if let Some(note) = notice(app, d) {
        player = player.push(note);
    }
    player = player
        .push(track(app, d))
        .push(seek(app, d))
        .push(transport(d))
        .push(volume(app, d))
        .push(rule::horizontal(crate::theme::tokens::BORDER).style(rl::line))
        .push(controls(d));

    let Some(queue) = up_next(d) else {
        return player.into();
    };
    if width < dim::PLAYER_MIN + dim::QUEUE_MIN + SP40 {
        column![player, queue].spacing(SECTION_GAP).into()
    } else {
        row![
            player.width(Length::FillPortion(PLAYER_SHARE)),
            container(queue).width(Length::FillPortion(QUEUE_SHARE)),
        ]
        .spacing(SP40)
        .align_y(Alignment::Start)
        .into()
    }
}

/// One-line notice for a room that can't be reached or follows another room.
fn notice<'a>(app: &'a App, d: &'a Device) -> Option<Element<'a, Message>> {
    if d.error.is_some() {
        return Some(
            row![
                tx::body("Can't reach this room.").style(tx::muted),
                widget::action("Retry", btn::secondary, Some(Message::Select(d.id()))),
            ]
            .spacing(SP16)
            .align_y(Alignment::Center)
            .into(),
        );
    }
    let leader = app.master_of(d)?;
    Some(
        row![
            tx::body(format!(
                "Playing with {}. Control playback there.",
                leader.name()
            ))
            .style(tx::muted),
            widget::action("Open", btn::secondary, Some(Message::Select(leader.id()))),
        ]
        .spacing(SP16)
        .align_y(Alignment::Center)
        .into(),
    )
}

/// Firmware placeholders ("Unknown", "unknow", "un_known") mean "no value".
fn clean(s: &str) -> &str {
    let t = s.trim();
    match t.to_ascii_lowercase().as_str() {
        "unknown" | "unknow" | "un_known" | "none" => "",
        _ => t,
    }
}

/// The source as the user thinks of it: streams over the network are "Wi-Fi".
fn input_of(p: &PlayerStatus) -> PlaySource {
    match p.source() {
        PlaySource::AirPlay
        | PlaySource::Dlna
        | PlaySource::Spotify
        | PlaySource::TidalConnect
        | PlaySource::Other(_) => PlaySource::Network,
        s => s,
    }
}

fn is_idle(p: &PlayerStatus) -> bool {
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

fn cover<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    if let Some(h) = d.art_url.as_ref().and_then(|u| app.art_cache.get(u)) {
        return image(h.clone())
            .width(dim::COVER)
            .height(dim::COVER)
            .content_fit(ContentFit::Cover)
            .border_radius(crate::theme::tokens::RADIUS.fader)
            .into();
    }
    // Empty cover: a disc with a hub.
    let hub = container(Space::new())
        .width(dim::COVER_HUB)
        .height(dim::COVER_HUB)
        .style(cont::cover_hub);
    let disc = container(hub)
        .center(dim::COVER_DISC)
        .style(cont::cover_disc);
    container(disc).center(dim::COVER).style(cont::cover).into()
}

fn track<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let mut info = column![].spacing(SP4);
    match d.player.as_ref() {
        Some(p) if !is_idle(p) || !clean(&p.title).is_empty() => {
            info = info.push(tx::label(&format_line(d, p)));
            let title = clean(&p.title);
            info = info.push(
                container(tx::display(if title.is_empty() {
                    input_of(p).label().into_owned()
                } else {
                    title.to_string()
                }))
                .padding(Padding {
                    top: SP8,
                    ..Padding::ZERO
                }),
            );
            let artist = clean(&p.artist);
            if !artist.is_empty() {
                info = info.push(tx::subheading(artist.to_string()));
            }
            let album = clean(&p.album);
            if !album.is_empty() {
                info = info.push(tx::body(album.to_string()).style(tx::muted));
            }
        }
        // Nothing playing: the source name as the title.
        Some(p) => {
            info = info.push(tx::label("Nothing playing"));
            info = info.push(
                container(tx::display(input_of(p).label().into_owned())).padding(Padding {
                    top: SP8,
                    ..Padding::ZERO
                }),
            );
        }
        None => {
            info = info.push(tx::body("Connecting…").style(tx::muted));
        }
    }
    row![
        cover(app, d),
        container(info).padding(Padding {
            bottom: SP4,
            ..Padding::ZERO
        })
    ]
    .spacing(SP32)
    .align_y(Alignment::End)
    .into()
}

/// "04:12", "1:02:03".
fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Track length without a leading zero: "8:20", "17:21", "1:02:03".
fn duration(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn seek<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(p) = d.player.as_ref().filter(|p| !is_idle(p)) else {
        return Space::new().into();
    };
    let total = p.totlen.unwrap_or(0) as f32 / 1000.0;
    let pos = app
        .seek_drag
        .unwrap_or(p.curpos.unwrap_or(0) as f32 / 1000.0)
        .min(total.max(0.0));
    if total <= 0.0 {
        // Live streams have no length: show elapsed time only.
        return tx::small(clock(pos)).into();
    }
    column![
        slider(0.0..=total, pos, Message::SeekDrag)
            .step(1.0_f32)
            .on_release(Message::SeekRelease)
            .style(sl::seek),
        row![
            widget::number_start(tx::small(clock(pos)), dim::NUMBER * 2.0),
            space::horizontal(),
            widget::number(
                tx::small(format!("\u{2212}{}", clock(total - pos))),
                dim::NUMBER * 2.0
            ),
        ],
    ]
    .spacing(SP8)
    .into()
}

fn transport(d: &Device) -> Element<'_, Message> {
    let p = d.player.as_ref();
    // Members follow their leader; idle rooms have nothing to control.
    let live = p.is_some_and(|p| !is_idle(p)) && !d.is_slave();
    let enabled = |m: Message| live.then_some(m);
    let mode = LoopMode::from_code(p.and_then(|p| p.loop_mode).unwrap_or(4));
    let repeat_icon = match mode {
        LoopMode::RepeatOne | LoopMode::ShuffleRepeatOne => Icon::RepeatOne,
        _ => Icon::Repeat,
    };
    let repeat_on = !matches!(mode, LoopMode::Sequential | LoopMode::Shuffle);
    let row = row![
        widget::icon_toggle(
            Icon::Shuffle,
            mode.is_shuffle(),
            enabled(Message::ToggleShuffle)
        ),
        widget::icon_button(Icon::SkipBack, enabled(Message::Send(Command::Previous))),
        widget::play_button(d.is_playing(), enabled(Message::TogglePlay)),
        widget::icon_button(Icon::SkipForward, enabled(Message::Send(Command::Next))),
        widget::icon_toggle(repeat_icon, repeat_on, enabled(Message::CycleRepeat)),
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
    row![
        widget::icon_button(
            if p.is_muted() {
                Icon::Muted
            } else {
                Icon::Volume
            },
            Some(Message::ToggleMute)
        ),
        column![
            slider(0..=100u8, vol, Message::VolumeDrag)
                .on_release(Message::VolumeRelease)
                .style(sl::volume),
            widget::ticks(),
        ]
        .spacing(SP4),
        widget::number(tx::value(vol.to_string()), SP32),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center)
    .into()
}

fn section<'a>(title: &str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![tx::label(title), body.into()].spacing(SP8).into()
}

fn controls(d: &Device) -> Element<'_, Message> {
    let mut r = row![].spacing(SP40);

    // Input: only the inputs this model has.
    if !d.inputs.is_empty() {
        let current = d.player.as_ref().map(input_of);
        let options: Vec<(PlaySource, String)> = d
            .inputs
            .iter()
            .map(|s| (*s, s.label().into_owned()))
            .collect();
        let options: Vec<(PlaySource, &str)> =
            options.iter().map(|(s, l)| (*s, l.as_str())).collect();
        r = r.push(section(
            "Input",
            widget::segmented(&options, current, Message::SelectInput),
        ));
    }

    // Presets: numbered keys; the preset name shows on hover.
    let presets: Vec<_> = d.presets.iter().filter(|p| !p.name.is_empty()).collect();
    if !presets.is_empty() {
        let mut keys = row![].spacing(SP8);
        for p in presets {
            let n = p.number.unwrap_or(0).clamp(1, 12) as u8;
            let key = button(
                container(tx::control(n.to_string()).font(crate::theme::INTER_MEDIUM))
                    .center(Length::Fill),
            )
            .width(HIT)
            .height(HIT)
            .padding(0)
            .style(btn::key)
            .on_press(Message::Send(Command::PlayPreset(n)));
            keys = keys.push(tooltip(
                key,
                container(tx::control(p.name.clone()))
                    .padding(Padding::from([SP4, SP8]))
                    .style(cont::popover),
                Position::Bottom,
            ));
        }
        r = r.push(section("Presets", keys));
    }

    // Sleep timer: each press steps Off → 15 → 30 → 45 → 60 → 90 min → Off.
    let sleep = match d.sleep {
        Some(s) if s > 0 => format!("{} min", s.div_ceil(60)),
        _ => "Off".to_string(),
    };
    r = r.push(section(
        "Sleep",
        button(
            container(
                row![icon::icon(Icon::Sleep, icon::SMALL), tx::control(sleep)]
                    .spacing(SP8)
                    .align_y(Alignment::Center),
            )
            .center_y(Length::Fill),
        )
        .height(HIT)
        .padding(Padding::from([0.0, SP12]))
        .style(btn::secondary)
        .on_press(Message::CycleSleep),
    ));

    r.wrap().vertical_spacing(SP28).into()
}

fn queue_row(item: &QueueItem) -> Element<'_, Message> {
    let dot: Element<'_, Message> = if item.current {
        container(Space::new())
            .width(dim::QUEUE_DOT)
            .height(dim::QUEUE_DOT)
            .style(cont::queue_current)
            .into()
    } else {
        Space::new().width(dim::QUEUE_DOT).into()
    };
    let title = if item.current {
        tx::body_medium(item.title.clone())
    } else {
        tx::body(item.title.clone())
    };
    row![
        dot,
        column![title, tx::small(item.artist.clone())].width(Length::Fill),
        tx::small(duration(item.secs)),
    ]
    .spacing(SP12)
    .align_y(Alignment::Center)
    .padding(Padding::from([SP12, 0.0]))
    .into()
}

/// Up next, when the queue is known (hidden otherwise).
fn up_next(d: &Device) -> Option<Element<'_, Message>> {
    if d.queue.is_empty() {
        return None;
    }
    // The reference reserves an "Edit" action here; queue editing arrives with M6.
    let header = container(tx::label("Up next"))
        .center_y(SP32)
        .padding(Padding {
            bottom: SP8,
            ..Padding::ZERO
        });
    let rows = widget::separated(d.queue.iter().map(queue_row));
    Some(
        container(column![header, rows].spacing(SP4))
            .padding(SP20)
            .width(Length::Fill)
            .style(cont::panel)
            .into(),
    )
}
