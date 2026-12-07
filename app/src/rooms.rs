//! Group rooms (`design/screens/Rooms.dc.html`): every group with its overall volume, each
//! member's channel and volume, the rooms that aren't in a group (with Join), and the
//! groups saved on the speakers. This page is about the whole home, not one room, so it has
//! no room header or tabs.

use crate::app::{App, Device, Message};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{BORDER, SP4, SP8, SP12, SP16, SP20, SP24, SP32, dim};
use crate::theme::{
    button as btn, container as cont, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::{Space, button, column, container, row, rule, slider, space};
use iced::{Alignment, Element, Fill, Length, Padding};
use std::net::IpAddr;
use wiim_proto::{Channel, Command};

/// Name and status column : volume column, as in the reference (200 : 280 flex basis).
const NAME_SHARE: u16 = 5;
const VOLUME_SHARE: u16 = 7;

pub fn view(app: &App, width: f32) -> Element<'_, Message> {
    let width = width.min(dim::ROOMS_MAX);
    let mut page = column![
        column![
            tx::title("Group rooms"),
            container(
                tx::body(
                    "Play the same music in several rooms. One room leads and the others \
                     follow its source and queue."
                )
                .style(tx::muted)
            )
            .max_width(dim::ROOMS_INTRO),
        ]
        .spacing(SP4)
    ]
    .spacing(SP32);

    let leaders = leaders(app);
    let single = leaders.len() == 1;
    for l in &leaders {
        page = page.push(group_panel(app, l, single));
    }

    let alone: Vec<&Device> = app
        .devices
        .iter()
        .filter(|d| !d.is_slave() && app.members_of(d).next().is_none())
        .collect();
    if !alone.is_empty() {
        let mut list = column![tx::label("Not in a group")].spacing(SP12);
        for d in &alone {
            list = list.push(alone_row(app, d, &leaders, &alone));
        }
        page = page.push(list);
    }

    if let Some(saved) = saved_groups(app, width) {
        page = page.push(saved);
    }

    if app.devices.is_empty() {
        page = page.push(tx::body("No rooms found yet.").style(tx::muted));
    }

    container(page).max_width(dim::ROOMS_MAX).into()
}

/// Rooms leading a group, in sidebar order.
fn leaders(app: &App) -> Vec<&Device> {
    app.devices
        .iter()
        .filter(|d| !d.is_slave() && app.members_of(d).next().is_some())
        .collect()
}

/// "playing", "paused", "standby, wakes on join", "offline".
fn state(d: &Device, joining: bool) -> &'static str {
    if d.error.is_some() {
        "offline"
    } else if d.is_playing() {
        "playing"
    } else if d
        .player
        .as_ref()
        .is_some_and(|p| p.state() == wiim_proto::PlaybackState::Paused)
    {
        "paused"
    } else if joining {
        "standby, wakes on join"
    } else {
        "standby"
    }
}

/// A room's dot, name (with an optional tag) and a second line.
fn room_cell<'a>(
    d: &'a Device,
    playing: bool,
    tag: Option<&'static str>,
    sub: String,
) -> Element<'a, Message> {
    let mut name = row![tx::body_medium(d.name().to_string())]
        .spacing(SP8)
        .align_y(Alignment::Center);
    if let Some(t) = tag {
        name = name.push(tx::label(t));
    }
    row![widget::room_dot(playing), column![name, tx::small(sub)]]
        .spacing(SP12)
        .align_y(Alignment::Center)
        .into()
}

fn group_panel<'a>(app: &'a App, leader: &'a Device, single: bool) -> Element<'a, Message> {
    let members: Vec<&Device> = app.members_of(leader).collect();
    let playing = leader.is_playing();

    // Each member's volume and channel as the leader reports them.
    let info = |m: &Device| {
        leader
            .slaves
            .iter()
            .find(|s| s.uuid.eq_ignore_ascii_case(m.uuid()))
    };
    let member_ip = |m: &Device| info(m).and_then(|s| s.ip_addr()).unwrap_or(m.found.ip);
    let member_volume = |m: &Device| {
        info(m)
            .map(|s| s.volume())
            .or(m.player.as_ref().map(|p| p.volume()))
            .unwrap_or(0)
    };
    let leader_volume = leader.player.as_ref().map(|p| p.volume()).unwrap_or(0);

    // Overall volume: the average of the rooms until it's dragged.
    let all = match app.group_volume_drag {
        Some((ip, v)) if ip == leader.found.ip => v,
        _ => {
            let vols: Vec<u32> = std::iter::once(leader_volume)
                .chain(members.iter().map(|m| member_volume(m)))
                .map(u32::from)
                .collect();
            (vols.iter().sum::<u32>() as f32 / vols.len() as f32).round() as u8
        }
    };
    let leader_ip = leader.found.ip;

    let names: Vec<&str> = std::iter::once(leader.name())
        .chain(members.iter().map(|m| m.name()))
        .collect();
    let header = row![
        column![
            tx::label(if single { "Current group" } else { "Group" }),
            tx::heading(names.join(" + ")),
        ]
        .spacing(SP4)
        .width(Length::FillPortion(NAME_SHARE)),
        row![
            tx::control("All").style(tx::muted),
            slider(0..=100u8, all, move |v| Message::GroupVolumeDrag(
                leader_ip, v
            ))
            .on_release(Message::GroupVolumeRelease)
            .style(sl::volume),
            widget::number(tx::value(all.to_string()), dim::ROOM_VOLUME),
        ]
        .spacing(SP12)
        .align_y(Alignment::Center)
        .width(Length::FillPortion(VOLUME_SHARE)),
        widget::action(
            "Ungroup",
            btn::secondary,
            Some(Message::SendTo(leader_ip, Command::Ungroup))
        ),
    ]
    .spacing(SP20)
    .align_y(Alignment::Center);

    let mut panel = column![
        container(header).padding(Padding::from([SP20, SP24])),
        rule::horizontal(BORDER).style(rl::line),
        member_row(
            app,
            leader,
            leader_ip,
            leader_volume,
            playing,
            Some("Leader"),
            None,
            None
        ),
    ];
    for m in members {
        let ip = member_ip(m);
        let channel = info(m).map(|s| s.channel()).unwrap_or(Channel::Stereo);
        panel = panel
            .push(rule::horizontal(BORDER).style(rl::line))
            .push(member_row(
                app,
                m,
                ip,
                member_volume(m),
                playing,
                None,
                Some((leader_ip, channel)),
                Some(Message::SendTo(leader_ip, Command::SlaveKickout(ip))),
            ));
    }
    container(panel).width(Fill).style(cont::panel).into()
}

/// One room in a group: name, channel (members only; the leader's own channel can't be
/// set yet), volume and Remove.
#[allow(clippy::too_many_arguments)]
fn member_row<'a>(
    app: &'a App,
    d: &'a Device,
    ip: IpAddr,
    volume: u8,
    playing: bool,
    tag: Option<&'static str>,
    channel: Option<(IpAddr, Channel)>,
    remove: Option<Message>,
) -> Element<'a, Message> {
    let v = match app.member_volume_drag {
        Some((dip, v)) if dip == ip => v,
        _ => volume,
    };
    let channel: Element<'a, Message> = match channel {
        Some((leader_ip, c)) => widget::segmented(
            &[
                (Channel::Left, "L"),
                (Channel::Stereo, "Stereo"),
                (Channel::Right, "R"),
            ],
            Some(c),
            move |c| Message::SendTo(leader_ip, Command::SlaveChannel(ip, c)),
        ),
        None => Space::new().into(),
    };
    let remove: Element<'a, Message> = match remove {
        Some(m) => widget::action("Remove", btn::quiet, Some(m)).into(),
        None => Space::new().into(),
    };
    container(
        row![
            container(room_cell(d, playing, tag, d.product.clone()))
                .width(Length::FillPortion(NAME_SHARE)),
            container(channel).width(dim::ROOM_CHANNEL),
            row![
                slider(0..=100u8, v, move |v| Message::MemberVolumeDrag(ip, v))
                    .on_release(Message::MemberVolumeRelease)
                    .style(sl::seek),
                widget::number(tx::body(v.to_string()), dim::ROOM_VOLUME),
            ]
            .spacing(SP12)
            .align_y(Alignment::Center)
            .width(Length::FillPortion(VOLUME_SHARE)),
            container(remove).align_right(dim::ROOM_REMOVE),
        ]
        .spacing(SP20)
        // Every row is as tall as its tallest control would be, with or without one.
        .height(crate::theme::tokens::HIT)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([SP12, SP24]))
    .into()
}

/// A room on its own, with a Join button for each group it could join. With no groups
/// yet, it can start one with any other room.
fn alone_row<'a>(
    app: &'a App,
    d: &'a Device,
    leaders: &[&'a Device],
    alone: &[&'a Device],
) -> Element<'a, Message> {
    let targets: Vec<&Device> = if leaders.is_empty() {
        alone.iter().copied().filter(|o| o.id() != d.id()).collect()
    } else {
        leaders.to_vec()
    };
    let mut r = row![
        container(room_cell(
            d,
            d.is_playing(),
            None,
            format!("{} · {}", d.product, state(d, !targets.is_empty())),
        ))
        .width(Fill)
    ]
    .spacing(SP8)
    .align_y(Alignment::Center);
    for t in targets {
        r = r.push(
            button(
                container(
                    row![
                        icon::icon(Icon::Plus, icon::TINY),
                        tx::control(format!("Join {}", t.name())).font(crate::theme::INTER_MEDIUM),
                    ]
                    .spacing(SP8)
                    .align_y(Alignment::Center),
                )
                .center_y(Fill),
            )
            .height(crate::theme::tokens::HIT)
            .padding(Padding::from([0.0, SP16]))
            .style(btn::primary)
            .on_press_maybe(
                (d.error.is_none() && t.error.is_none())
                    .then(|| Message::AddToGroup(d.id(), t.id())),
            ),
        );
    }
    let _ = app;
    container(r)
        .padding(Padding::from([SP12, SP24]))
        .width(Fill)
        .style(cont::outlined_panel)
        .into()
}

/// Groups saved on the speakers, as cards. Pressing one recreates it.
fn saved_groups(app: &App, width: f32) -> Option<Element<'_, Message>> {
    let mut seen: Vec<&str> = Vec::new();
    let mut cards: Vec<Element<'_, Message>> = Vec::new();
    for owner in &app.devices {
        for g in &owner.name_groups {
            if seen.contains(&g.group_id.as_str()) {
                continue;
            }
            seen.push(&g.group_id);
            let mut names: Vec<String> = Vec::new();
            if !g
                .slavelist
                .iter()
                .any(|m| m.uuid.eq_ignore_ascii_case(owner.uuid()))
            {
                names.push(owner.name().to_string());
            }
            names.extend(g.slavelist.iter().map(|m| {
                app.devices
                    .iter()
                    .find(|d| d.uuid().eq_ignore_ascii_case(&m.uuid))
                    .map(|d| d.name().to_string())
                    .unwrap_or_else(|| m.name.clone())
            }));
            cards.push(
                button(
                    column![
                        tx::body_medium(g.group_name.clone()),
                        tx::small(names.join(" · ")),
                    ]
                    .spacing(SP4),
                )
                .width(Fill)
                .padding(Padding::from([SP16, SP20]))
                .style(btn::card)
                .on_press(Message::SendTo(
                    owner.found.ip,
                    Command::SetCurrentNameGroup(g.group_id.clone()),
                ))
                .into(),
            );
        }
    }
    if cards.is_empty() {
        return None;
    }
    // As many cards per row as fit at their minimum width.
    let per_row = (((width + SP12) / (dim::ROOM_CARD_MIN + SP12)).floor() as usize).max(1);
    let mut grid = column![].spacing(SP12);
    let mut it = cards.into_iter().peekable();
    while it.peek().is_some() {
        let mut r = row![].spacing(SP12);
        for _ in 0..per_row {
            r = r.push(match it.next() {
                Some(c) => container(c).width(Length::FillPortion(1)),
                None => container(Space::new()).width(Length::FillPortion(1)),
            });
        }
        grid = grid.push(r);
    }
    // Saving the current group needs `multiroom:savenamegrouplist`, whose payload isn't
    // traced yet, so the reference's "Save current group…" is left out.
    Some(
        column![row![tx::label("Saved groups"), space::horizontal()], grid]
            .spacing(SP12)
            .into(),
    )
}
