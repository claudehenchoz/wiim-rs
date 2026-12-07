//! Group rooms (`design/screens/Rooms.dc.html`): every group with its overall volume, each
//! member's channel and volume, the rooms that aren't in a group (with Join), and the
//! groups saved on the speakers. This page is about the whole home, not one room, so it has
//! no room header or tabs.

use crate::app::{App, Device, GroupBusy, Message};
use crate::theme::icon::Icon;
use crate::theme::tokens::{BORDER, HIT, SECTION_GAP, SP4, SP8, SP12, SP16, SP20, SP24, dim};
use crate::theme::{
    button as btn, container as cont, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::{Space, button, column, container, row, rule, slider};
use iced::{Alignment, Element, Fill, Length, Padding};
use std::net::IpAddr;
use wiim_proto::{Channel, Command};

/// Name and status column : volume column, as in the reference (200 : 280 flex basis).
const NAME_SHARE: u16 = 5;
const VOLUME_SHARE: u16 = 7;

/// A room another can join, in the "Join…" drop-down.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    id: String,
    name: String,
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

pub fn view(app: &App, width: f32) -> Element<'_, Message> {
    let width = width.min(dim::ROOMS_MAX);
    // Narrow pages put each row's controls under its name.
    let stacked = width < dim::ROOMS_STACK;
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
    .spacing(SECTION_GAP);

    let leaders = leaders(app);
    let single = leaders.len() == 1;
    for l in &leaders {
        page = page.push(group_panel(app, l, single, stacked));
    }

    let alone: Vec<&Device> = app
        .devices
        .iter()
        .filter(|d| !d.is_slave() && app.members_of(d).next().is_none())
        .collect();
    if !alone.is_empty() {
        let rows = widget::separated(
            alone
                .iter()
                .map(|d| alone_row(app, d, &leaders, &alone, stacked)),
        );
        page = page.push(
            column![
                tx::label("Not in a group"),
                container(rows).width(Fill).style(cont::panel)
            ]
            .spacing(SP12),
        );
    }

    if let Some(saved) = saved_groups(app, width) {
        page = page.push(saved);
    }

    if app.devices.is_empty() {
        page = page.push(widget::note(if app.discovering {
            "Searching for rooms on this network…"
        } else {
            "No rooms found."
        }));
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
    if d.is_offline() {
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
    row![
        widget::room_dot(playing),
        column![name, widget::one_line(tx::small(sub))]
    ]
    .spacing(SP12)
    .align_y(Alignment::Center)
    .into()
}

fn group_panel<'a>(
    app: &'a App,
    leader: &'a Device,
    single: bool,
    stacked: bool,
) -> Element<'a, Message> {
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
    let idle = app.group_busy.is_none();

    let names: Vec<&str> = std::iter::once(leader.name())
        .chain(members.iter().map(|m| m.name()))
        .collect();
    let title = column![
        tx::label(if single { "Current group" } else { "Group" }),
        tx::heading(names.join(" + ")),
    ]
    .spacing(SP4);
    let volume = row![
        tx::control("All").style(tx::muted),
        widget::with_value(
            slider(0..=100u8, all, move |v| Message::GroupVolumeDrag(
                leader_ip, v
            ))
            .on_release(Message::GroupVolumeRelease)
            .style(sl::volume),
            all.to_string(),
        )
        .width(Fill),
    ]
    .spacing(SP12)
    .align_y(Alignment::Center);
    let ungroup = widget::action(
        if app.group_busy == Some(GroupBusy::Ungroup(leader_ip)) {
            "Ungrouping…"
        } else {
            "Ungroup"
        },
        btn::secondary,
        idle.then_some(Message::SendTo(leader_ip, Command::Ungroup)),
    );
    let header: Element<'a, Message> = if stacked {
        column![
            row![title.width(Fill), ungroup]
                .spacing(SP12)
                .align_y(Alignment::Center),
            volume,
        ]
        .spacing(SP12)
        .into()
    } else {
        row![
            title.width(Length::FillPortion(NAME_SHARE)),
            volume.width(Length::FillPortion(VOLUME_SHARE)),
            ungroup,
        ]
        .spacing(SP20)
        .align_y(Alignment::Center)
        .into()
    };

    let mut panel = column![
        container(header).padding(Padding::from([dim::PANEL_PAD, SP24])),
        rule::horizontal(BORDER).style(rl::line),
        member_row(
            app,
            leader,
            leader_ip,
            leader_volume,
            playing,
            Some("Leader"),
            None,
            None,
            stacked,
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
                stacked,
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
    stacked: bool,
) -> Element<'a, Message> {
    let v = match app.member_volume_drag {
        Some((dip, v)) if dip == ip => v,
        _ => volume,
    };
    let has_channel = channel.is_some();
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
        Some(m) => widget::action(
            if app.group_busy == Some(GroupBusy::Remove(ip)) {
                "Removing…"
            } else {
                "Remove"
            },
            btn::quiet,
            app.group_busy.is_none().then_some(m),
        )
        .into(),
        None => Space::new().into(),
    };
    let name = room_cell(d, playing, tag, d.product.clone());
    let volume = widget::with_value(
        slider(0..=100u8, v, move |v| Message::MemberVolumeDrag(ip, v))
            .on_release(Message::MemberVolumeRelease)
            .style(sl::volume),
        v.to_string(),
    );
    let body: Element<'a, Message> = if stacked {
        let mut controls = row![].spacing(SP16).align_y(Alignment::Center);
        if has_channel {
            controls = controls.push(channel);
        }
        column![
            row![container(name).width(Fill), remove]
                .spacing(SP12)
                .align_y(Alignment::Center)
                .height(HIT),
            controls.push(volume.width(Fill)),
        ]
        .spacing(SP8)
        .into()
    } else {
        row![
            container(name).width(Length::FillPortion(NAME_SHARE)),
            container(channel).width(dim::ROOM_CHANNEL),
            volume.width(Length::FillPortion(VOLUME_SHARE)),
            container(remove).align_right(dim::ROOM_REMOVE),
        ]
        .spacing(SP20)
        // Every row is as tall as its tallest control would be, with or without one.
        .height(HIT)
        .align_y(Alignment::Center)
        .into()
    };
    container(body).padding(Padding::from([SP12, SP24])).into()
}

/// A room on its own, with a way into each group it could join. With no groups yet, it
/// can start one with any other room. One target gets a button; several share a drop-down.
fn alone_row<'a>(
    app: &'a App,
    d: &'a Device,
    leaders: &[&'a Device],
    alone: &[&'a Device],
    stacked: bool,
) -> Element<'a, Message> {
    let targets: Vec<&Device> = if leaders.is_empty() {
        alone.iter().copied().filter(|o| o.id() != d.id()).collect()
    } else {
        leaders.to_vec()
    };
    let joining = app.group_busy == Some(GroupBusy::Join(d.found.ip));
    let name = room_cell(
        d,
        d.is_playing(),
        None,
        format!("{} · {}", d.product, state(d, !targets.is_empty())),
    );
    let available: Vec<&Device> = targets
        .iter()
        .copied()
        .filter(|t| !d.is_offline() && !t.is_offline() && app.group_busy.is_none())
        .collect();
    let join: Element<'a, Message> = match targets.as_slice() {
        [] => Space::new().into(),
        _ if joining => widget::action("Joining…", btn::secondary, None::<Message>).into(),
        [t] => widget::action_icon(
            Icon::Plus,
            format!("Join {}", t.name()),
            btn::secondary,
            (!available.is_empty()).then(|| Message::AddToGroup(d.id(), t.id())),
        )
        .into(),
        _ if available.is_empty() => {
            widget::action("Join…", btn::secondary, None::<Message>).into()
        }
        _ => {
            let options: Vec<Target> = available
                .iter()
                .map(|t| Target {
                    id: t.id(),
                    name: t.name().to_string(),
                })
                .collect();
            let member = d.id();
            widget::menu("Join…", options, move |t: Target| {
                Message::AddToGroup(member.clone(), t.id)
            })
        }
    };
    let body: Element<'a, Message> = if stacked {
        column![name, join].spacing(SP8).into()
    } else {
        row![container(name).width(Fill), join]
            .spacing(SP12)
            .align_y(Alignment::Center)
            .into()
    };
    container(body)
        .padding(Padding::from([SP12, SP24]))
        .width(Fill)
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
            let starting = app.group_busy == Some(GroupBusy::Saved(g.group_id.clone()));
            cards.push(
                button(
                    column![
                        widget::one_line(tx::body_medium(g.group_name.clone())),
                        widget::one_line(tx::small(if starting {
                            "Starting…".to_string()
                        } else {
                            names.join(" · ")
                        })),
                    ]
                    .spacing(SP4),
                )
                .width(Fill)
                .padding(Padding::from([SP16, dim::PANEL_PAD]))
                .style(btn::card)
                .on_press_maybe(app.group_busy.is_none().then(|| {
                    Message::SendTo(
                        owner.found.ip,
                        Command::SetCurrentNameGroup(g.group_id.clone()),
                    )
                }))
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
        column![tx::label("Saved groups"), grid]
            .spacing(SP12)
            .into(),
    )
}
