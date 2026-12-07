//! Preset editing on the Settings page: move a preset to another number, or clear it. The
//! device keeps presets as one list (UPnP PlayQueue `GetKeyMapping` / `SetKeyMapping`); each
//! edit reads the list fresh, changes it and writes it back whole, as the WiiM Home app does.

use crate::app::{App, Confirm, Device, Message};
use crate::theme::icon::Icon;
use crate::theme::tokens::{SP4, SP12, dim};
use crate::theme::{text as tx, widget};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, row};
use iced::{Alignment, Element, Length, Padding, Task};
use std::time::Duration;
use wiim_upnp::{KeyMap, Renderer};

/// Wait before reading the list again after a write, and retry a failed read.
const SETTLE: Duration = Duration::from_millis(1500);
const RETRIES: u32 = 3;

/// Numbers the editor always shows; more appear when used.
const MIN_SHOWN: usize = 6;
const MAX_SHOWN: usize = 12;

#[derive(Debug, Clone)]
pub enum PresetMsg {
    Loaded(String, Box<Option<Renderer>>, Result<KeyMap, String>),
    /// Exchange presets A and B (1-based).
    Swap(u32, u32),
    /// Clear preset N (after the confirmation).
    Clear(u32),
    Done(String, Result<(), String>),
    /// Read the list again after a failed load.
    Retry,
}

#[derive(Debug, Clone, Copy)]
enum Edit {
    Swap(u32, u32),
    Clear(u32),
}

fn apply(map: &mut KeyMap, edit: Edit) -> bool {
    match edit {
        Edit::Swap(a, b) => map.swap(a, b),
        Edit::Clear(n) => map.clear(n),
    }
}

impl App {
    /// Read the preset list, after `delay`, retrying while the device settles.
    pub(crate) fn load_presets(&self, id: &str, delay: Duration) -> Task<Message> {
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
                        match Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                            .await
                        {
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
                    match r.key_mapping().await {
                        Ok(m) => return (Some(r), Ok(m)),
                        Err(e) => last = e.to_string(),
                    }
                }
                (Some(r), Err(last))
            },
            move |(r, m)| Message::PresetEdit(PresetMsg::Loaded(id.clone(), Box::new(r), m)),
        )
    }

    pub(crate) fn update_presets(&mut self, msg: PresetMsg) -> Task<Message> {
        match msg {
            PresetMsg::Loaded(id, renderer, result) => {
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                if renderer.is_some() {
                    d.renderer = *renderer;
                }
                match result {
                    Ok(m) => {
                        d.key_map = Some(m);
                        self.presets_failed = false;
                    }
                    Err(e) => {
                        // With nothing loaded yet the editor offers Retry.
                        self.presets_failed = d.key_map.is_none();
                        self.fail("read the presets", e);
                    }
                }
                Task::none()
            }
            PresetMsg::Retry => {
                self.presets_failed = false;
                match self.selected.clone() {
                    Some(id) => self.load_presets(&id, Duration::ZERO),
                    None => Task::none(),
                }
            }
            PresetMsg::Swap(a, b) => self.edit_presets(Edit::Swap(a, b)),
            PresetMsg::Clear(n) => self.edit_presets(Edit::Clear(n)),
            PresetMsg::Done(id, result) => {
                if let Err(e) = result {
                    self.fail("change the presets", e);
                }
                // Read both the list and the httpapi presets the keys play.
                Task::batch([
                    self.load_presets(&id, SETTLE),
                    self.reload_preset_keys(&id, SETTLE),
                ])
            }
        }
    }

    fn edit_presets(&mut self, edit: Edit) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        let demo = self.demo;
        let Some(d) = self.device_mut(&id) else {
            return Task::none();
        };
        // Show the change at once; the reload confirms it.
        if let Some(m) = d.key_map.as_mut() {
            apply(m, edit);
        }
        if demo {
            if let Some(m) = &d.key_map {
                crate::demo::sync_presets(d, &m.clone());
            }
            return Task::none();
        }
        let (ip, renderer) = (d.found.ip, d.renderer.clone());
        Task::perform(
            async move {
                let r = match renderer {
                    Some(r) => r,
                    None => Renderer::connect(wiim_upnp::shared_http().clone(), &ip.to_string())
                        .await
                        .map_err(|e| e.to_string())?,
                };
                // Change the list as the device has it now, not our copy.
                let mut map = r.key_mapping().await.map_err(|e| e.to_string())?;
                if !apply(&mut map, edit) {
                    return Err("that preset no longer exists".to_string());
                }
                r.set_key_mapping(&map).await.map_err(|e| e.to_string())
            },
            move |r| Message::PresetEdit(PresetMsg::Done(id.clone(), r)),
        )
    }
}

/// "Radio", "Spotify", "Media server".
fn source_label(source: &str) -> String {
    match source {
        "CustomRadio" | "newTuneIn" | "TuneIn" | "iHeartRadio" | "RadioNet" => "Radio".into(),
        "UPnPServer" => "Media server".into(),
        "SPOTIFY" | "Spotify" => "Spotify".into(),
        "" => String::new(),
        s => {
            let lower = s.to_lowercase();
            let mut c = lower.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

/// "4 set".
pub fn summary(d: &Device) -> String {
    let n = match &d.key_map {
        Some(m) => m.keys.iter().filter(|k| !k.is_empty()).count(),
        None => d.presets.iter().filter(|p| !p.name.is_empty()).count(),
    };
    match n {
        0 => "None".into(),
        n => format!("{n} set"),
    }
}

/// The editor under the Presets row.
pub fn editor<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(map) = &d.key_map else {
        return if app.presets_failed {
            widget::note_with_action(
                "Couldn't read the presets.",
                "Retry",
                Message::PresetEdit(PresetMsg::Retry),
            )
        } else {
            widget::note("Loading presets…")
        };
    };
    let used = map
        .keys
        .iter()
        .rposition(|k| !k.is_empty())
        .map_or(0, |i| i + 1);
    // One free number after the last preset, to move into.
    let shown = (used + 1).clamp(MIN_SHOWN, MAX_SHOWN).min(map.keys.len());
    let rows = widget::separated(map.keys.iter().take(shown).enumerate().map(|(i, k)| {
        let n = i as u32 + 1;
        let number = widget::number(tx::body_medium(n.to_string()), dim::PRESET_NUMBER);
        let label: Element<'_, Message> = if k.is_empty() {
            tx::body("Empty").style(tx::muted).into()
        } else {
            column![
                widget::one_line(tx::body(k.display_name().to_string())),
                widget::one_line(tx::small(source_label(&k.source))),
            ]
            .into()
        };
        let mut r = row![number, container(label).width(Length::Fill)]
            .spacing(SP12)
            .align_y(Alignment::Center);
        if app.confirm == Some(Confirm::ClearPreset(n)) {
            r = r.push(widget::confirm(
                format!("Clear preset {n}?"),
                "Clear",
                Message::ConfirmYes,
                Message::ConfirmNo,
            ));
        } else {
            let swap = |to: u32| Message::PresetEdit(PresetMsg::Swap(n, to));
            let both_empty = |to: u32| k.is_empty() && map.get(to).is_none_or(|t| t.is_empty());
            let small = |i: Icon, tip: &'static str, m: Option<Message>| {
                widget::tip(widget::small_icon_button(i, m), tip, Position::Top)
            };
            r = r.push(small(
                Icon::ChevronUp,
                "Move up",
                (n > 1 && !both_empty(n - 1)).then(|| swap(n - 1)),
            ));
            r = r.push(small(
                Icon::ChevronDown,
                "Move down",
                (n < shown as u32 && !both_empty(n + 1)).then(|| swap(n + 1)),
            ));
            r = r.push(small(
                Icon::Close,
                "Clear…",
                (!k.is_empty()).then_some(Message::AskConfirm(Confirm::ClearPreset(n))),
            ));
        }
        container(r).padding(Padding::from([SP4, 0.0])).into()
    }));
    column![
        rows,
        tx::small("Move a preset with the arrows. New presets are saved from the WiiM Home app."),
    ]
    .spacing(SP12)
    .into()
}
