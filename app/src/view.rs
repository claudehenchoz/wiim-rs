use crate::app::{App, Device, Message, Tab};
use iced::widget::{
    button, column, container, image, pick_list, row, scrollable, slider, space, text, text_input,
};
use iced::{Alignment, Element, Fill, Length};
use wiim_proto::{Channel, Command, LoopMode, PlaySource, PlaybackState};

pub fn view(app: &App) -> Element<'_, Message> {
    if let Some(g) = &app.gallery {
        return crate::gallery::view(g).map(Message::Gallery);
    }
    let body = row![sidebar(app), main_pane(app)].height(Fill);
    let mut root = column![body];
    if let Some(s) = &app.status_line {
        root = root.push(
            container(text(s).size(13))
                .padding([6, 12])
                .width(Fill)
                .style(container::secondary),
        );
    }
    root.into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let header = row![
        text("Devices").size(18),
        space::horizontal(),
        button(
            text(if app.discovering {
                "Scanning…"
            } else {
                "Rescan"
            })
            .size(13)
        )
        .on_press_maybe((!app.discovering).then_some(Message::Rescan))
        .style(button::secondary),
    ]
    .align_y(Alignment::Center);

    // Leaders (and standalone devices) first, each followed by its members, indented.
    let entry = |d: &Device, indent: bool| -> Element<'_, Message> {
        let selected = app.selected.as_deref() == Some(d.id().as_str());
        let subtitle = match d.player.as_ref() {
            Some(p) if p.state() == PlaybackState::Playing && !p.title.is_empty() => {
                format!("▶ {}", p.title)
            }
            _ => d.product.clone(),
        };
        let name = if indent {
            format!("↳ {}", d.name())
        } else {
            d.name().to_string()
        };
        let item = column![text(name).size(15), text(subtitle).size(12)].spacing(2);
        let b = button(item)
            .width(Fill)
            .padding([8, 10])
            .on_press(Message::Select(d.id()))
            .style(if selected {
                button::primary
            } else {
                button::text
            });
        row![space::horizontal().width(if indent { 16 } else { 0 }), b].into()
    };
    let mut list = column![].spacing(4);
    for d in app.devices.iter().filter(|d| app.master_of(d).is_none()) {
        list = list.push(entry(d, false));
        for m in app.members_of(d) {
            list = list.push(entry(m, true));
        }
    }

    let manual = row![
        text_input("Add by IP…", &app.manual_ip)
            .on_input(Message::ManualIpChanged)
            .on_submit(Message::AddManual)
            .size(13),
        button(text("Add").size(13))
            .on_press(Message::AddManual)
            .style(button::secondary),
    ]
    .spacing(6);

    container(
        column![header, scrollable(list).height(Fill), manual]
            .spacing(12)
            .padding(14),
    )
    .width(260)
    .height(Fill)
    .style(container::dark)
    .into()
}

fn fmt_time(secs: i64) -> String {
    let secs = secs.max(0);
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn main_pane(app: &App) -> Element<'_, Message> {
    let Some(d) = app.selected_device() else {
        let msg = if app.discovering {
            "Looking for WiiM devices…"
        } else {
            "Select a device"
        };
        return container(text(msg).size(18)).center(Fill).into();
    };
    let tab = |label: &'static str, t: Tab| {
        button(text(label).size(14))
            .on_press(Message::SetTab(t))
            .style(if app.tab == t {
                button::primary
            } else {
                button::text
            })
    };
    let tabs = row![
        tab("Now playing", Tab::NowPlaying),
        tab("EQ", Tab::Eq),
        tab("Settings", Tab::Settings)
    ]
    .spacing(6);
    let content: Element<'_, Message> = match app.tab {
        Tab::NowPlaying => column![
            now_playing(app, d),
            multiroom(app, d),
            presets(d),
            device_info(d)
        ]
        .spacing(24)
        .into(),
        Tab::Eq if d.caps.supports(wiim_proto::SettingType::Eq) => crate::eq::view(app, d),
        Tab::Eq => text("This device has no EQ.").size(14).into(),
        Tab::Settings => crate::settings::view(app, d),
    };
    container(scrollable(column![tabs, content].spacing(18).padding(24)))
        .width(Fill)
        .height(Fill)
        .into()
}

fn now_playing<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let art: Element<'a, Message> = match d.art_url.as_ref().and_then(|u| app.art_cache.get(u)) {
        Some(h) => image(h.clone()).width(220).height(220).into(),
        None => container(text("♪").size(72))
            .center(220)
            .style(container::rounded_box)
            .into(),
    };

    let Some(p) = d.player.as_ref() else {
        let msg = d.error.clone().unwrap_or_else(|| "Connecting…".into());
        return row![art, text(msg)].spacing(24).into();
    };

    let title = if p.title.is_empty() {
        "Nothing playing".to_string()
    } else {
        p.title.clone()
    };
    let mut sub = vec![];
    if !p.artist.is_empty() {
        sub.push(p.artist.clone());
    }
    if !p.album.is_empty() {
        sub.push(p.album.clone());
    }
    let format = d.meta.as_ref().map(|m| {
        let mut parts = vec![];
        if let Ok(rate) = m.sample_rate.parse::<f32>() {
            parts.push(format!("{} kHz", rate / 1000.0));
        }
        if !m.bit_depth.is_empty() && m.bit_depth != "0" {
            parts.push(format!("{}-bit", m.bit_depth));
        }
        if !m.bit_rate.is_empty() && m.bit_rate != "0" {
            parts.push(format!("{} kbps", m.bit_rate));
        }
        parts.join(" · ")
    });

    let playing = p.state() == PlaybackState::Playing;
    let loop_mode = LoopMode::from_code(p.loop_mode.unwrap_or(4));
    let repeat_label = match loop_mode {
        LoopMode::RepeatAll | LoopMode::ShuffleRepeat => "Repeat: all",
        LoopMode::RepeatOne | LoopMode::ShuffleRepeatOne => "Repeat: one",
        _ => "Repeat: off",
    };
    let ctl =
        |label: &'a str, msg: Message| button(text(label).size(16)).padding([8, 14]).on_press(msg);
    let transport = row![
        ctl(
            if loop_mode.is_shuffle() {
                "Shuffle ✓"
            } else {
                "Shuffle"
            },
            Message::ToggleShuffle
        )
        .style(button::secondary),
        ctl("⏮", Message::Send(Command::Previous)),
        ctl(if playing { "⏸" } else { "▶" }, Message::TogglePlay).style(button::success),
        ctl("⏭", Message::Send(Command::Next)),
        ctl(repeat_label, Message::CycleRepeat).style(button::secondary),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let total = p.totlen.unwrap_or(0) as f32 / 1000.0;
    let pos = app
        .seek_drag
        .unwrap_or(p.curpos.unwrap_or(0) as f32 / 1000.0);
    let progress: Element<'a, Message> = if total > 0.0 {
        row![
            text(fmt_time(pos as i64)).size(12),
            slider(0.0..=total, pos.min(total), Message::SeekDrag).on_release(Message::SeekRelease),
            text(fmt_time(total as i64)).size(12),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else if pos > 0.0 {
        text(format!("{} elapsed", fmt_time(pos as i64)))
            .size(12)
            .into()
    } else {
        space::vertical().height(0).into()
    };

    let vol = app.volume_drag.unwrap_or(p.volume());
    let volume = row![
        button(text(if p.is_muted() { "🔇" } else { "🔊" }).size(16))
            .on_press(Message::ToggleMute)
            .style(button::text),
        slider(0..=100u8, vol, Message::VolumeDrag)
            .on_release(Message::VolumeRelease)
            .width(260),
        text(format!("{vol}")).size(13).width(32),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // Firmware keeps reporting mode 99 ("slave") for a while after leaving a group.
    let current = match p.source() {
        PlaySource::Slave if !d.is_slave() => PlaySource::Idle,
        other => other,
    };
    // Only the inputs this model has, once known; every switchable input until then.
    let choices: Vec<PlaySource> = if d.inputs.is_empty() {
        PlaySource::SWITCHABLE.to_vec()
    } else {
        d.inputs.clone()
    };
    let selected_input = choices.iter().copied().find(|s| *s == current);
    let input = row![
        text("Input").size(13),
        pick_list(
            choices.into_iter().map(SourceItem).collect::<Vec<_>>(),
            selected_input.map(SourceItem),
            |s| { Message::SelectInput(s.0) }
        )
        .placeholder(current.label().into_owned())
        .text_size(13),
        text(format!("Now: {}", current.label())).size(12),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut info = column![text(title).size(26)].spacing(6);
    if !sub.is_empty() {
        info = info.push(text(sub.join(" — ")).size(16));
    }
    if let Some(f) = format.filter(|f| !f.is_empty()) {
        info = info.push(text(f).size(12));
    }
    let info = info
        .push(space::vertical().height(8))
        .push(progress)
        .push(transport)
        .push(volume)
        .push(input);

    row![art, info.width(Fill)].spacing(28).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SourceItem(PlaySource);

impl std::fmt::Display for SourceItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.label())
    }
}

fn presets(d: &Device) -> Element<'_, Message> {
    if d.presets.is_empty() {
        return space::vertical().height(0).into();
    }
    let buttons =
        d.presets
            .iter()
            .filter(|p| !p.name.is_empty())
            .fold(row![].spacing(8), |r, p| {
                let n = p.number.unwrap_or(0).clamp(1, 12) as u8;
                r.push(
                    button(
                        column![text(format!("{n}")).size(11), text(&p.name).size(13)].spacing(2),
                    )
                    .padding([8, 12])
                    .on_press(Message::Send(Command::PlayPreset(n)))
                    .style(button::secondary),
                )
            });
    column![
        text("Presets").size(18),
        scrollable(buttons.wrap()).direction(scrollable::Direction::Vertical(Default::default()))
    ]
    .spacing(10)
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
