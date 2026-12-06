//! The device settings page.
//!
//! The page follows the WiiM Home layout: groups and entries come from the bundled
//! `device_settings_config.json`, filtered by the device's capabilities. Entries implemented so
//! far get live controls; the rest name the milestone that will add them.

use crate::app::{App, Confirm, Device, Message, Tab};
use iced::widget::{button, column, container, pick_list, row, slider, text, text_input, toggler};
use iced::{Alignment, Element, Fill, Length};
use wiim_proto::settings::{
    ActiveOutput, AlarmSlot, AudioInput, PowerModeTime, SoundCardMode, VolumeStepKind,
    output_mode_label,
};
use wiim_proto::{Client, Command, SettingType};

/// Everything the settings page shows, fetched in one go. Each part is optional because
/// support varies by model and firmware.
#[derive(Debug, Clone, Default)]
pub struct SettingsData {
    pub sleep_remaining: Option<u32>,
    pub volume_steps: Vec<(VolumeStepKind, u8)>,
    pub prompts_disabled: Option<bool>,
    pub outputs: Vec<String>,
    pub active_output: Option<ActiveOutput>,
    pub sound_cards: Vec<SoundCardMode>,
    pub inputs: Vec<AudioInput>,
    pub power: Option<PowerModeTime>,
    pub alarms: Vec<AlarmSlot>,
}

pub async fn load(client: Client) -> SettingsData {
    let (sleep, prompts, outputs, active, cards, inputs, power) = tokio::join!(
        client.sleep_timer(),
        client.low_priority_prompt_disabled(),
        client.audio_outputs(),
        client.active_output(),
        client.sound_card_modes(),
        client.audio_inputs_enabled(),
        client.power_mode_time(),
    );
    let (b, r, c) = tokio::join!(
        client.volume_step(VolumeStepKind::Button),
        client.volume_step(VolumeStepKind::Remote),
        client.volume_step(VolumeStepKind::Cec),
    );
    let (a0, a1, a2) = tokio::join!(client.alarm(0), client.alarm(1), client.alarm(2));
    SettingsData {
        sleep_remaining: sleep.ok(),
        volume_steps: VolumeStepKind::ALL
            .into_iter()
            .zip([b, r, c])
            .filter_map(|(k, v)| v.ok().map(|v| (k, v)))
            .collect(),
        prompts_disabled: prompts.ok(),
        outputs: outputs
            .map(|o| o.outputs.into_iter().map(|m| m.mode).collect())
            .unwrap_or_default(),
        active_output: active.ok(),
        sound_cards: cards.unwrap_or_default(),
        inputs: inputs.map(|i| i.inputs).unwrap_or_default(),
        power: power.ok(),
        alarms: [a0, a1, a2]
            .into_iter()
            .map(Result::unwrap_or_default)
            .collect(),
    }
}

/// Sleep timer choices in minutes (0 = off).
const SLEEP_CHOICES: [u32; 7] = [0, 15, 30, 45, 60, 90, 120];
const STEP_CHOICES: [u8; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SleepChoice(pub u32);

impl std::fmt::Display for SleepChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            0 => f.write_str("Off"),
            m => write!(f, "{m} min"),
        }
    }
}

fn label(s: &str) -> iced::widget::Text<'_> {
    text(s).size(13).width(Length::Fixed(170.0))
}

fn fmt_duration(secs: i64) -> String {
    match secs {
        s if s <= 0 => "off".into(),
        s if s % 3600 == 0 => format!("{} h", s / 3600),
        s if s % 60 == 0 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

pub fn view<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(data) = d.settings.as_ref() else {
        return text("Loading settings…").size(14).into();
    };
    let mut page = column![].spacing(18);

    for (group, settings) in d.caps.grouped() {
        let mut rows =
            column![text(wiim_proto::Capabilities::group_label(group)).size(18)].spacing(10);
        // The sleep timer lives on the app's player screen; we keep it with the device basics.
        if group == "Device" {
            let remaining = data.sleep_remaining.unwrap_or(0);
            let current = SLEEP_CHOICES
                .into_iter()
                .find(|m| *m * 60 >= remaining && remaining > 0)
                .map(SleepChoice);
            rows = rows.push(
                row![
                    label("Sleep timer"),
                    pick_list(SLEEP_CHOICES.map(SleepChoice), current, |c| {
                        Message::Setting(Command::SetShutdown(c.0 * 60))
                    })
                    .placeholder("Off")
                    .text_size(13),
                    text(if remaining > 0 {
                        format!("{} min left", remaining.div_ceil(60))
                    } else {
                        String::new()
                    })
                    .size(12),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        for s in settings {
            rows = rows.push(setting_row(app, d, data, s));
        }
        page = page.push(
            container(rows)
                .padding(16)
                .width(Fill)
                .style(container::rounded_box),
        );
    }
    page.into()
}

fn planned(s: SettingType) -> Element<'static, Message> {
    row![
        label(s.label()),
        text(format!("planned for {}", s.planned_milestone())).size(12)
    ]
    .spacing(10)
    .into()
}

fn setting_row<'a>(
    app: &'a App,
    d: &'a Device,
    data: &'a SettingsData,
    s: SettingType,
) -> Element<'a, Message> {
    let status = &d.found.status;
    match s {
        SettingType::Rename => row![
            label("Name"),
            text_input(d.name(), &app.rename_text)
                .on_input(Message::RenameChanged)
                .on_submit(Message::RenameSubmit)
                .size(13)
                .width(260),
            button(text("Rename").size(13))
                .on_press_maybe(
                    (!app.rename_text.trim().is_empty() && app.rename_text.trim() != d.name())
                        .then_some(Message::RenameSubmit)
                )
                .style(button::secondary),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
        SettingType::DeviceInfo => {
            let mut info = vec![d.product.clone(), format!("firmware {}", status.firmware)];
            if let Some(t) = status.temperature_cpu {
                info.push(format!("CPU {t} °C"));
            }
            if !status.date.is_empty() {
                info.push(format!(
                    "clock {} {}",
                    status.date.replace(':', "-"),
                    status.time
                ));
            }
            row![label("Device info"), text(info.join(" · ")).size(13)]
                .spacing(10)
                .into()
        }
        SettingType::NetworkStatus => row![
            label("Network"),
            text(format!("{} · {}", status.connection_summary(), d.found.ip)).size(13)
        ]
        .spacing(10)
        .into(),
        SettingType::Alarm => {
            let active: Vec<String> = data
                .alarms
                .iter()
                .enumerate()
                .filter(|(_, a)| a.enabled())
                .map(|(i, a)| format!("#{} at {}", i + 1, a.time))
                .collect();
            let summary = if active.is_empty() {
                "No alarms set".to_string()
            } else {
                active.join(", ")
            };
            row![
                label("Alarms"),
                text(format!("{summary} (editing planned for M6)")).size(13)
            ]
            .spacing(10)
            .into()
        }
        SettingType::StandbyMode => {
            let summary = data
                .power
                .as_ref()
                .map(|p| {
                    format!(
                        "idle after {}, standby after {}, {}",
                        fmt_duration(p.idle.unwrap_or(0)),
                        fmt_duration(p.standby.unwrap_or(0)),
                        match p.poweroff.unwrap_or(0) {
                            s if s > 0 => format!("powers off after {}", fmt_duration(s)),
                            _ => "never powers off".into(),
                        }
                    )
                })
                .unwrap_or_else(|| "not reported".into());
            row![label("Standby"), text(summary).size(13)]
                .spacing(10)
                .into()
        }
        SettingType::AudioSettings => {
            let current = status.max_volume.unwrap_or(100).clamp(0, 100) as u8;
            let v = app.max_volume_drag.unwrap_or(current);
            row![
                label("Maximum volume"),
                slider(0..=100u8, v, Message::MaxVolumeDrag)
                    .on_release(Message::MaxVolumeRelease)
                    .width(260),
                text(format!("{v}")).size(13),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        }
        SettingType::AudioOutput => {
            let active = data
                .active_output
                .as_ref()
                .map(|a| output_mode_label(&a.mode))
                .unwrap_or_else(|| "unknown".into());
            let card = data
                .sound_cards
                .iter()
                .find(|c| Some(&c.mode) == data.active_output.as_ref().map(|a| &a.mode))
                .map(|c| c.card.summary())
                .filter(|s| !s.is_empty())
                .map(|s| format!(" ({s})"))
                .unwrap_or_default();
            let available: Vec<String> =
                data.outputs.iter().map(|m| output_mode_label(m)).collect();
            column![
                row![
                    label("Audio output"),
                    text(format!("{active}{card}")).size(13)
                ]
                .spacing(10),
                row![
                    label(""),
                    text(format!(
                        "Available: {} (switching planned for M7)",
                        available.join(", ")
                    ))
                    .size(12)
                ]
                .spacing(10),
            ]
            .spacing(4)
            .into()
        }
        SettingType::AudioInput => {
            let inputs: Vec<String> = data
                .inputs
                .iter()
                .map(|i| {
                    let name = i
                        .source()
                        .map(|s| s.label().into_owned())
                        .unwrap_or_else(|| i.mode.clone());
                    if i.enabled() {
                        name
                    } else {
                        format!("{name} (hidden)")
                    }
                })
                .collect();
            row![label("Audio inputs"), text(inputs.join(", ")).size(13)]
                .spacing(10)
                .into()
        }
        SettingType::KnobVolumeStep => {
            let mut col = column![].spacing(6);
            for (kind, step) in &data.volume_steps {
                let kind = *kind;
                col = col.push(
                    row![
                        label(kind.label()),
                        pick_list(STEP_CHOICES, Some(*step), move |n| {
                            Message::Setting(Command::SetVolumeStep(kind, n))
                        })
                        .text_size(13),
                        text("per click").size(12),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
            }
            col.into()
        }
        SettingType::PromptSound => match data.prompts_disabled {
            Some(disabled) => row![
                label("Voice prompts"),
                toggler(!disabled)
                    .on_toggle(|on| Message::Setting(Command::SetLowPriorityPromptDisabled(!on)))
                    .size(18),
                text("Status sounds such as \"connected\"").size(12),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
            None => planned(s),
        },
        SettingType::Reboot => {
            let confirm = |c: Confirm, ask: &'a str| -> Element<'a, Message> {
                if app.confirm == Some(c) {
                    row![
                        text(ask).size(13),
                        button(text("Yes").size(13))
                            .on_press(Message::ConfirmYes)
                            .style(button::danger),
                        button(text("Cancel").size(13))
                            .on_press(Message::ConfirmNo)
                            .style(button::secondary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
                } else {
                    let (title, style): (&str, fn(&iced::Theme, button::Status) -> button::Style) =
                        match c {
                            Confirm::Reboot => ("Restart", button::secondary),
                            Confirm::FactoryReset => ("Factory reset", button::danger),
                        };
                    button(text(title).size(13))
                        .on_press(Message::AskConfirm(c))
                        .style(style)
                        .into()
                }
            };
            row![
                label("Restart & reset"),
                confirm(Confirm::Reboot, "Restart the device?"),
                confirm(
                    Confirm::FactoryReset,
                    "Erase all settings and Wi-Fi configuration?"
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        }
        SettingType::Eq => row![
            label("EQ"),
            button(text("Open EQ").size(13))
                .on_press(Message::SetTab(Tab::Eq))
                .style(button::secondary),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
        other => planned(other),
    }
}
