//! Alarms on the Settings page (UPnP RenderingControl alarm queue): list them, turn them on
//! and off, delete them, and add or edit one that plays a preset or switches to line in.

use crate::app::{App, Device, Message};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{HIT, SP4, SP8, SP12, SP16, SP20, SP24, dim};
use crate::theme::{button as btn, slider as sl, text as tx, widget};
use chrono::{NaiveTime, Timelike};
use iced::widget::{button, column, container, row, slider, text_input};
use iced::{Alignment, Element, Length, Task};
use std::time::Duration;
use wiim_proto::PlaySource;
use wiim_upnp::{Alarm, AlarmAction, KeyMap, Renderer};

/// The device needs a moment after an alarm write.
const SETTLE: Duration = Duration::from_millis(1000);
const RETRIES: u32 = 3;

const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// How long an alarm plays, in minutes (0 = until stopped).
const DURATIONS: [(u32, &str); 5] = [
    (15, "15 min"),
    (30, "30 min"),
    (60, "1 h"),
    (120, "2 h"),
    (0, "No limit"),
];

/// What a new or edited alarm plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plays {
    /// Preset number, its name, and the stored queue it plays.
    Preset(u32, String, String),
    LineIn,
}

impl std::fmt::Display for Plays {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Plays::Preset(n, name, _) => write!(f, "Preset {n} · {name}"),
            Plays::LineIn => f.write_str("Line in"),
        }
    }
}

/// The add / edit form.
#[derive(Debug, Clone)]
pub struct AlarmForm {
    /// The alarm being edited (`clock_N`), or `None` when adding.
    pub editing: Option<String>,
    pub hour: u8,
    pub minute: u8,
    pub days: [bool; 7],
    pub plays: Option<Plays>,
    pub volume: u8,
    pub minutes: u32,
    pub label: String,
    /// Kept when editing an alarm whose action the form can't show.
    keep: Option<AlarmAction>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub enum AlarmMsg {
    Loaded(
        String,
        Box<Option<Renderer>>,
        Result<(Vec<Alarm>, Option<KeyMap>), String>,
    ),
    Add,
    Edit(String),
    Cancel,
    Hour(u8),
    Minute(u8),
    Day(usize),
    Plays(Plays),
    Volume(u8),
    Minutes(u32),
    Label(String),
    Save,
    Toggle(String, bool),
    AskDelete(String),
    CancelDelete,
    Delete(String),
    Done(String, Result<(), String>),
}

#[derive(Debug, Clone)]
enum Edit {
    Save(Alarm),
    Toggle(String, bool),
    Delete(String),
}

impl App {
    /// Read the alarms and the presets they can play, after `delay`.
    pub(crate) fn load_alarms(&self, id: &str, delay: Duration) -> Task<Message> {
        if self.demo {
            return Task::none();
        }
        let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
            return Task::none();
        };
        let (ip, renderer, id) = (d.found.ip, d.renderer.clone(), id.to_string());
        Task::perform(
            async move {
                tokio::time::sleep(delay).await;
                let r = match renderer {
                    Some(r) => r,
                    None => {
                        match Renderer::connect(wiim_upnp::default_http(), &ip.to_string()).await {
                            Ok(r) => r,
                            Err(e) => return (None, Err(e.to_string())),
                        }
                    }
                };
                let mut last = String::new();
                for attempt in 0..RETRIES {
                    if attempt > 0 {
                        tokio::time::sleep(SETTLE).await;
                    }
                    match r.alarms().await {
                        Ok(a) => {
                            // The presets are only needed to pick what plays.
                            let keys = r.key_mapping().await.ok();
                            return (Some(r), Ok((a, keys)));
                        }
                        Err(e) => last = e.to_string(),
                    }
                }
                (Some(r), Err(last))
            },
            move |(r, a)| Message::Alarm(AlarmMsg::Loaded(id.clone(), Box::new(r), a)),
        )
    }

    pub(crate) fn update_alarms(&mut self, msg: AlarmMsg) -> Task<Message> {
        match msg {
            AlarmMsg::Loaded(id, renderer, result) => {
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                if renderer.is_some() {
                    d.renderer = *renderer;
                }
                match result {
                    Ok((alarms, keys)) => {
                        d.alarms = Some(alarms);
                        if keys.is_some() {
                            d.key_map = keys;
                        }
                    }
                    Err(e) => self.status_line = Some(format!("Couldn't read the alarms: {e}")),
                }
                Task::none()
            }
            AlarmMsg::Add => {
                let volume = self
                    .selected_device()
                    .and_then(|d| d.player.as_ref())
                    .map_or(20, |p| p.volume());
                let plays = self
                    .selected_device()
                    .and_then(|d| choices(d).into_iter().next());
                self.alarm_form = Some(AlarmForm {
                    editing: None,
                    hour: 7,
                    minute: 0,
                    days: [true, true, true, true, true, false, false],
                    plays,
                    volume,
                    minutes: 30,
                    label: String::new(),
                    keep: None,
                    enabled: true,
                });
                self.alarm_confirm = None;
                Task::none()
            }
            AlarmMsg::Edit(name) => {
                let Some(d) = self.selected_device() else {
                    return Task::none();
                };
                let Some(a) = d.alarms.iter().flatten().find(|a| a.name == name) else {
                    return Task::none();
                };
                let options = choices(d);
                let (plays, keep) = match &a.action {
                    AlarmAction::LineIn => (Some(Plays::LineIn), None),
                    AlarmAction::PlayQueue(q) => match options
                        .iter()
                        .find(|p| matches!(p, Plays::Preset(_, _, queue) if queue == q))
                    {
                        Some(p) => (Some(p.clone()), None),
                        None => (None, Some(a.action.clone())),
                    },
                    other => (None, Some(other.clone())),
                };
                self.alarm_form = Some(AlarmForm {
                    editing: Some(a.name.clone()),
                    hour: a.time.hour() as u8,
                    minute: a.time.minute() as u8,
                    days: a.days,
                    plays,
                    volume: a.volume,
                    minutes: a.play_secs / 60,
                    label: a.alias.clone(),
                    keep,
                    enabled: a.enabled,
                });
                self.alarm_confirm = None;
                Task::none()
            }
            AlarmMsg::Cancel => {
                self.alarm_form = None;
                Task::none()
            }
            AlarmMsg::Hour(h) => self.with_form(|f| f.hour = h.min(23)),
            AlarmMsg::Minute(m) => self.with_form(|f| f.minute = m.min(59)),
            AlarmMsg::Day(i) => self.with_form(|f| {
                if let Some(d) = f.days.get_mut(i) {
                    *d = !*d;
                }
            }),
            AlarmMsg::Plays(p) => self.with_form(|f| {
                f.plays = Some(p);
                f.keep = None;
            }),
            AlarmMsg::Volume(v) => self.with_form(|f| f.volume = v.min(100)),
            AlarmMsg::Minutes(m) => self.with_form(|f| f.minutes = m),
            AlarmMsg::Label(s) => self.with_form(|f| f.label = s.chars().take(32).collect()),
            AlarmMsg::Save => {
                let Some(f) = self.alarm_form.take() else {
                    return Task::none();
                };
                let action = match (&f.plays, &f.keep) {
                    (_, Some(keep)) => keep.clone(),
                    (Some(Plays::Preset(_, _, queue)), None) => {
                        AlarmAction::PlayQueue(queue.clone())
                    }
                    (Some(Plays::LineIn), None) => AlarmAction::LineIn,
                    (None, None) => {
                        self.alarm_form = Some(f);
                        return Task::none();
                    }
                };
                let at =
                    NaiveTime::from_hms_opt(f.hour.into(), f.minute.into(), 0).unwrap_or_default();
                let alarm = Alarm {
                    // Filled in from the device's list when adding.
                    name: f.editing.clone().unwrap_or_default(),
                    alias: if f.label.trim().is_empty() {
                        "Alarm".into()
                    } else {
                        f.label.trim().to_string()
                    },
                    time: wiim_upnp::next_time(at, &f.days, wiim_upnp::local_now()),
                    days: f.days,
                    action,
                    volume: f.volume,
                    play_secs: f.minutes * 60,
                    enabled: f.enabled,
                };
                self.edit_alarms(Edit::Save(alarm))
            }
            AlarmMsg::Toggle(name, on) => self.edit_alarms(Edit::Toggle(name, on)),
            AlarmMsg::AskDelete(name) => {
                self.alarm_confirm = Some(name);
                Task::none()
            }
            AlarmMsg::CancelDelete => {
                self.alarm_confirm = None;
                Task::none()
            }
            AlarmMsg::Delete(name) => {
                self.alarm_confirm = None;
                self.edit_alarms(Edit::Delete(name))
            }
            AlarmMsg::Done(id, result) => {
                if let Err(e) = result {
                    self.status_line = Some(format!("Couldn't change the alarms: {e}"));
                }
                self.load_alarms(&id, SETTLE)
            }
        }
    }

    fn with_form(&mut self, f: impl FnOnce(&mut AlarmForm)) -> Task<Message> {
        if let Some(form) = self.alarm_form.as_mut() {
            f(form);
        }
        Task::none()
    }

    fn edit_alarms(&mut self, edit: Edit) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        let demo = self.demo;
        let Some(d) = self.device_mut(&id) else {
            return Task::none();
        };
        // Show the change at once (and keep it in demo mode).
        if let Some(list) = d.alarms.as_mut() {
            apply(list, &edit);
        }
        if demo {
            return Task::none();
        }
        let (ip, renderer) = (d.found.ip, d.renderer.clone());
        Task::perform(
            async move {
                let r = match renderer {
                    Some(r) => r,
                    None => Renderer::connect(wiim_upnp::default_http(), &ip.to_string())
                        .await
                        .map_err(|e| e.to_string())?,
                };
                let err = |e: wiim_upnp::Error| e.to_string();
                match edit {
                    Edit::Save(mut a) => {
                        if a.name.is_empty() {
                            // Pick a free name from the device's own list.
                            let current = r.alarms().await.map_err(err)?;
                            a.name = wiim_upnp::free_alarm_name(&current)
                                .ok_or("All alarm slots are in use.")?
                                .to_string();
                        }
                        r.set_alarm(&a).await.map_err(err)
                    }
                    Edit::Toggle(name, on) => {
                        let current = r.alarms().await.map_err(err)?;
                        let mut a = current
                            .into_iter()
                            .find(|a| a.name == name)
                            .ok_or("That alarm no longer exists.")?;
                        a.enabled = on;
                        a.reschedule(wiim_upnp::local_now());
                        r.set_alarm(&a).await.map_err(err)
                    }
                    Edit::Delete(name) => r.delete_alarm(&name).await.map_err(err),
                }
            },
            move |r| Message::Alarm(AlarmMsg::Done(id.clone(), r)),
        )
    }
}

/// Apply an edit to the local list.
fn apply(list: &mut Vec<Alarm>, edit: &Edit) {
    match edit {
        Edit::Save(a) => {
            let mut a = a.clone();
            if a.name.is_empty() {
                match wiim_upnp::free_alarm_name(list) {
                    Some(n) => a.name = n.into(),
                    None => return,
                }
            }
            match list.iter_mut().find(|x| x.name == a.name) {
                Some(x) => *x = a,
                None => list.push(a),
            }
        }
        Edit::Toggle(name, on) => {
            if let Some(a) = list.iter_mut().find(|a| a.name == *name) {
                a.enabled = *on;
                a.reschedule(wiim_upnp::local_now());
            }
        }
        Edit::Delete(name) => list.retain(|a| a.name != *name),
    }
}

/// What an alarm can play on this room: its presets, and line in when it has one.
fn choices(d: &Device) -> Vec<Plays> {
    let mut out: Vec<Plays> = d
        .key_map
        .iter()
        .flat_map(|m| m.keys.iter().enumerate())
        .filter(|(_, k)| !k.is_empty())
        .map(|(i, k)| Plays::Preset(i as u32 + 1, k.display_name().to_string(), k.name.clone()))
        .collect();
    if d.inputs.contains(&PlaySource::LineIn) {
        out.push(Plays::LineIn);
    }
    out
}

/// "Mon–Fri", "Every day", "Sat, Sun", "Once".
fn days_label(days: &[bool; 7]) -> String {
    match days {
        [false, false, false, false, false, false, false] => "Once".into(),
        [true, true, true, true, true, true, true] => "Every day".into(),
        [true, true, true, true, true, false, false] => "Mon–Fri".into(),
        [false, false, false, false, false, true, true] => "Weekends".into(),
        _ => days
            .iter()
            .zip(DAY_NAMES)
            .filter(|(on, _)| **on)
            .map(|(_, n)| n)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// "Preset 3 · Radio One", "Line in".
fn action_label(d: &Device, a: &AlarmAction) -> String {
    match a {
        AlarmAction::LineIn => "Line in".into(),
        AlarmAction::PlayQueue(q) => {
            let preset = d.key_map.as_ref().and_then(|m| {
                m.keys
                    .iter()
                    .position(|k| !k.is_empty() && k.name == *q)
                    .map(|i| (i + 1, m.keys[i].display_name().to_string()))
            });
            match preset {
                Some((n, name)) => format!("Preset {n} · {name}"),
                None => q.split("_#~").next().unwrap_or(q).to_string(),
            }
        }
        AlarmAction::Other { method, .. } => method.clone(),
    }
}

fn duration_label(secs: u32) -> String {
    match secs / 60 {
        0 => "until stopped".into(),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{m} min"),
    }
}

/// "2 on", "1 set", "None": for the Alarms row.
pub fn summary(d: &Device) -> Option<String> {
    let list = d.alarms.as_ref()?;
    let on = list.iter().filter(|a| a.enabled).count();
    Some(match (list.len(), on) {
        (0, _) => "None".into(),
        (_, 0) => format!("{} off", list.len()),
        (_, on) => format!("{on} on"),
    })
}

/// The editor under the Alarms row.
pub fn editor<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(list) = &d.alarms else {
        return tx::body("Reading alarms…").style(tx::muted).into();
    };
    if let Some(f) = &app.alarm_form {
        return form(d, f);
    }
    let mut rows = column![].spacing(SP4);
    for a in list {
        let detail = format!(
            "{} · {} · {}",
            days_label(&a.days),
            action_label(d, &a.action),
            duration_label(a.play_secs)
        );
        let info = column![
            row![
                container(tx::value(a.time.format("%H:%M").to_string())).width(dim::ALARM_TIME),
                tx::body(a.alias.clone()),
            ]
            .spacing(SP12)
            .align_y(Alignment::Center),
            tx::small(detail),
        ]
        .spacing(SP4)
        .width(Length::Fill);
        let name = a.name.clone();
        let mut r = row![info].spacing(SP8).align_y(Alignment::Center);
        if app.alarm_confirm.as_deref() == Some(&a.name) {
            r = r.push(tx::control("Delete this alarm?").style(tx::muted));
            r = r.push(widget::action(
                "Delete",
                btn::danger,
                Some(Message::Alarm(AlarmMsg::Delete(name))),
            ));
            r = r.push(widget::action(
                "Cancel",
                btn::quiet,
                Some(Message::Alarm(AlarmMsg::CancelDelete)),
            ));
        } else {
            let toggle_name = name.clone();
            r = r.push(widget::toggle(
                a.enabled,
                Some(move |on| Message::Alarm(AlarmMsg::Toggle(toggle_name.clone(), on))),
            ));
            r = r.push(widget::action(
                "Edit",
                btn::quiet,
                Some(Message::Alarm(AlarmMsg::Edit(name.clone()))),
            ));
            r = r.push(
                button(container(icon::icon(Icon::Close, icon::TINY)).center(Length::Fill))
                    .width(HIT)
                    .height(HIT)
                    .padding(0)
                    .style(btn::icon)
                    .on_press(Message::Alarm(AlarmMsg::AskDelete(name))),
            );
        }
        rows = rows.push(container(r).padding([SP8, 0.0]));
    }
    let full = wiim_upnp::free_alarm_name(list).is_none();
    let add = widget::action(
        "Add alarm",
        btn::secondary,
        (!full).then_some(Message::Alarm(AlarmMsg::Add)),
    );
    let mut col = column![];
    if list.is_empty() {
        col = col.push(tx::body("No alarms.").style(tx::muted));
    }
    col = col
        .push(rows)
        .push(row![add].spacing(SP12).align_y(Alignment::Center));
    if full {
        col = col.push(tx::small("This room holds four alarms."));
    }
    col.spacing(SP12).into()
}

/// A labelled line of the form.
fn field<'a>(label: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![tx::label(label), control.into()]
        .spacing(SP8)
        .into()
}

fn form<'a>(d: &'a Device, f: &'a AlarmForm) -> Element<'a, Message> {
    let hours: Vec<String> = (0..24).map(|h| format!("{h:02}")).collect();
    let minutes: Vec<String> = (0..60).step_by(5).map(|m| format!("{m:02}")).collect();
    let minute_shown = format!("{:02}", f.minute);
    let time = row![
        widget::picker(hours, Some(format!("{:02}", f.hour)), |h: String| {
            Message::Alarm(AlarmMsg::Hour(h.parse().unwrap_or(0)))
        }),
        tx::value(":"),
        widget::picker(
            if minutes.contains(&minute_shown) {
                minutes
            } else {
                let mut m = minutes;
                m.push(minute_shown.clone());
                m.sort();
                m
            },
            Some(minute_shown),
            |m: String| Message::Alarm(AlarmMsg::Minute(m.parse().unwrap_or(0))),
        ),
    ]
    .spacing(SP8)
    .align_y(Alignment::Center);

    let mut days = row![].spacing(SP8);
    for (i, name) in DAY_NAMES.iter().enumerate() {
        days = days.push(
            button(container(tx::control(*name)).center_y(Length::Fill))
                .height(HIT)
                .padding([0.0, SP12])
                .style(btn::chip(f.days[i]))
                .on_press(Message::Alarm(AlarmMsg::Day(i))),
        );
    }
    let repeat = column![
        days.wrap().vertical_spacing(SP8),
        tx::small(if f.days.iter().all(|d| !d) {
            "No days chosen: rings once.".to_string()
        } else {
            days_label(&f.days)
        }),
    ]
    .spacing(SP8);

    let options = choices(d);
    let plays: Element<'_, Message> = if let Some(keep) = &f.keep {
        tx::body(format!("{} (set elsewhere)", action_label(d, keep))).into()
    } else if options.is_empty() {
        tx::body("This room has no presets to wake to. Save one in the WiiM Home app.")
            .style(tx::muted)
            .into()
    } else {
        widget::picker(options, f.plays.clone(), |p| {
            Message::Alarm(AlarmMsg::Plays(p))
        })
    };

    let volume = row![
        slider(0..=100u8, f.volume, |v| Message::Alarm(AlarmMsg::Volume(v))).style(sl::seek),
        widget::number(tx::value(f.volume.to_string()), SP20 + SP12),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center);

    let duration = widget::segmented(&DURATIONS, Some(f.minutes), |m| {
        Message::Alarm(AlarmMsg::Minutes(m))
    });

    let label = text_input("Alarm", &f.label)
        .on_input(|s| Message::Alarm(AlarmMsg::Label(s)))
        .size(crate::theme::tokens::size::CONTROL)
        .padding(SP12)
        .style(crate::theme::text_input::field);

    let can_save = f.keep.is_some() || f.plays.is_some();
    let actions = row![
        widget::action(
            if f.editing.is_some() {
                "Save"
            } else {
                "Add alarm"
            },
            btn::primary,
            can_save.then_some(Message::Alarm(AlarmMsg::Save)),
        ),
        widget::action("Cancel", btn::quiet, Some(Message::Alarm(AlarmMsg::Cancel))),
    ]
    .spacing(SP12);

    column![
        field("Time", time),
        field("Repeat", repeat),
        field("Plays", plays),
        field("Volume", volume),
        field("Plays for", duration),
        field("Label", label),
        actions,
    ]
    .spacing(SP24)
    .into()
}
