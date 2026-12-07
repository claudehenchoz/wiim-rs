//! The Settings page (`design/screens/Settings.dc.html`).
//!
//! Which rows appear comes from the bundled `device_settings_config.json`, filtered by the
//! device's capabilities, and only for settings wiim-rs can read or change today. They are
//! grouped into the reference's sections: General, Audio output, Inputs, Network, Streaming
//! and Firmware. Each row is a label plus a value (with a chevron when it opens an editor
//! underneath), a toggle, or a small action. Restart and reset sit on their own row.

use crate::app::{App, Confirm, Device, Message};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{BORDER, SP4, SP8, SP12, SP16, dim};
use crate::theme::{
    button as btn, container as cont, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::{Space, button, column, container, row, rule, slider};
use iced::{Alignment, Element, Fill, Length, Padding};
use wiim_proto::settings::{
    ActiveOutput, AlarmSlot, AudioInput, PowerModeTime, VolumeStepKind, output_mode_label,
};
use wiim_proto::{Client, Command, DeviceStatus, SettingType};

/// Everything the settings page shows, fetched in one go. Each part is optional because
/// support varies by model and firmware.
#[derive(Debug, Clone, Default)]
pub struct SettingsData {
    pub volume_steps: Vec<(VolumeStepKind, u8)>,
    pub prompts_disabled: Option<bool>,
    pub active_output: Option<ActiveOutput>,
    pub inputs: Vec<AudioInput>,
    pub power: Option<PowerModeTime>,
    pub alarms: Vec<AlarmSlot>,
    pub status_light: Option<bool>,
    pub volume_light: Option<bool>,
    /// The outputs this model has (`AUDIO_OUTPUT_*_MODE`).
    pub output_modes: Vec<String>,
    /// Sound cards it can switch between.
    pub sound_cards: Vec<wiim_proto::settings::SoundCardMode>,
    /// Bluetooth devices paired before (with the connected one marked).
    pub bt_history: Option<wiim_proto::bluetooth::BtList>,
}

pub async fn load(client: Client) -> SettingsData {
    // All at once: the client sends them one after another on the room's open connection,
    // which is far quicker than a connection each.
    let (
        prompts,
        active,
        inputs,
        power,
        (b, r, c),
        (a0, a1, a2),
        (status_light, volume_light),
        (outputs, cards, bt_history),
    ) = tokio::join!(
        client.low_priority_prompt_disabled(),
        client.active_output(),
        client.audio_inputs_enabled(),
        client.power_mode_time(),
        async {
            tokio::join!(
                client.volume_step(VolumeStepKind::Button),
                client.volume_step(VolumeStepKind::Remote),
                client.volume_step(VolumeStepKind::Cec),
            )
        },
        async { tokio::join!(client.alarm(0), client.alarm(1), client.alarm(2)) },
        async { tokio::join!(client.status_light(), client.volume_light()) },
        async {
            tokio::join!(
                client.audio_outputs(),
                client.sound_card_modes(),
                client.bt_history(),
            )
        },
    );
    SettingsData {
        volume_steps: VolumeStepKind::ALL
            .into_iter()
            .zip([b, r, c])
            .filter_map(|(k, v)| v.ok().map(|v| (k, v)))
            .collect(),
        prompts_disabled: prompts.ok(),
        active_output: active.ok(),
        inputs: inputs.map(|i| i.inputs).unwrap_or_default(),
        power: power.ok(),
        status_light: status_light.ok(),
        volume_light: volume_light.ok(),
        output_modes: outputs
            .map(|o| o.outputs.into_iter().map(|m| m.mode).collect())
            .unwrap_or_default(),
        sound_cards: cards.unwrap_or_default(),
        bt_history: bt_history.ok(),
        alarms: [a0, a1, a2]
            .into_iter()
            .map(Result::unwrap_or_default)
            .collect(),
    }
}

/// A row whose editor is open underneath it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Name,
    Presets,
    Alarms,
    Standby,
    Bluetooth,
    MaxVolume,
    Step(VolumeStepKind),
}

const STEP_CHOICES: [u8; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// "20 min", "2 h"; `None` for 0 (never).
fn duration(secs: i64) -> Option<String> {
    match secs {
        s if s <= 0 => None,
        s if s % 3600 == 0 => Some(format!("{} h", s / 3600)),
        s if s % 60 == 0 => Some(format!("{} min", s / 60)),
        s => Some(format!("{s} s")),
    }
}

/// "Home · strong", "Ethernet".
fn wifi(status: &DeviceStatus) -> String {
    if status.is_wired() {
        return "Ethernet".into();
    }
    let name = if status.essid.is_empty() {
        "Connected"
    } else {
        status.essid.as_str()
    };
    match status.rssi.filter(|r| *r != 0) {
        Some(r) => {
            let q = match r {
                r if r >= -60 => "strong",
                r if r >= -70 => "good",
                _ => "weak",
            };
            format!("{name} · {q}")
        }
        None => name.to_string(),
    }
}

fn step_label(kind: VolumeStepKind) -> &'static str {
    match kind {
        VolumeStepKind::Button => "Knob volume step",
        VolumeStepKind::Remote => "Remote volume step",
        VolumeStepKind::Cec => "TV remote volume step",
    }
}

/// One settings row.
enum Row<'a> {
    /// A value that opens an editor underneath when pressed (and whether it is open).
    Nav(&'static str, String, Detail, bool),
    /// A read-only value.
    Value(&'static str, String),
    Toggle(&'static str, bool, fn(bool) -> Message),
    /// A label with buttons on the right.
    Actions(&'static str, Element<'a, Message>),
    /// The editor of the open row.
    Editor(Element<'a, Message>),
}

struct Section<'a> {
    title: &'static str,
    rows: Vec<Row<'a>>,
}

pub fn view<'a>(app: &'a App, d: &'a Device, width: f32) -> Element<'a, Message> {
    let Some(data) = d.settings.as_ref() else {
        return widget::note("Loading settings…");
    };
    let supports = |t: SettingType| d.caps.supports(t);
    let status = &d.found.status;
    let open = app.settings_detail;
    let nav = |label: &'static str, value: String, detail: Detail| {
        Row::Nav(label, value, detail, open == Some(detail))
    };
    // Two columns when both fit at their minimum width, as in the reference.
    let columns = if width >= 2.0 * dim::SETTINGS_PANEL_MIN + SP16 {
        2
    } else {
        1
    };
    // What a control on the right of a row can take, leaving room for the label.
    let panel_width = (width - SP16 * (columns - 1) as f32) / columns as f32;
    let control_width = (panel_width - 2.0 * dim::PANEL_PAD) / 2.0;

    let mut general = Section {
        title: "General",
        rows: vec![],
    };
    let mut output = Section {
        title: "Audio output",
        rows: vec![],
    };
    let mut inputs = Section {
        title: "Inputs",
        rows: vec![],
    };
    let mut network = Section {
        title: "Network",
        rows: vec![],
    };
    let mut firmware = Section {
        title: "Firmware",
        rows: vec![],
    };

    if supports(SettingType::Rename) {
        general
            .rows
            .push(nav("Name", d.name().to_string(), Detail::Name));
        if open == Some(Detail::Name) {
            general.rows.push(Row::Editor(rename_editor(app, d)));
        }
    }
    if supports(SettingType::DeviceInfo) {
        general.rows.push(Row::Value("Model", d.product.clone()));
    }
    if supports(SettingType::Preset) {
        general
            .rows
            .push(nav("Presets", crate::presets::summary(d), Detail::Presets));
        if open == Some(Detail::Presets) {
            general
                .rows
                .push(Row::Editor(crate::presets::editor(app, d)));
        }
    }
    if supports(SettingType::StandbyMode)
        && let Some(p) = &data.power
    {
        // The app's Standby setting is the idle interval.
        let secs = p.idle.unwrap_or(-1);
        let v = duration(secs)
            .map(|t| format!("After {t}"))
            .unwrap_or_else(|| "Never".into());
        general.rows.push(nav("Standby", v, Detail::Standby));
        if open == Some(Detail::Standby) {
            general.rows.push(Row::Editor(standby_editor(secs)));
        }
    }
    if supports(SettingType::Alarm) {
        let v = crate::alarms::summary(d).unwrap_or_else(|| {
            match data.alarms.iter().filter(|a| a.enabled()).count() {
                0 => "None".to_string(),
                n => format!("{n} on"),
            }
        });
        general.rows.push(nav("Alarms", v, Detail::Alarms));
        if open == Some(Detail::Alarms) {
            general
                .rows
                .push(Row::Editor(crate::alarms::editor(app, d)));
        }
    }
    if supports(SettingType::PromptSound)
        && let Some(disabled) = data.prompts_disabled
    {
        general
            .rows
            .push(Row::Toggle("Prompt sounds", !disabled, |on| {
                Message::Setting(Command::SetLowPriorityPromptDisabled(!on))
            }));
    }
    if supports(SettingType::StatusLight)
        && let Some(on) = data.status_light
    {
        general.rows.push(Row::Toggle("Status light", on, |on| {
            Message::Setting(Command::SetStatusLight(on))
        }));
    }
    if supports(SettingType::VolumeLight)
        && let Some(on) = data.volume_light
    {
        general.rows.push(Row::Toggle("Volume light", on, |on| {
            Message::Setting(Command::SetVolumeLight(on))
        }));
    }

    if supports(SettingType::Trigger) {
        // As in the app, the trigger can't be switched off while the room plays: the
        // amplifier it controls would cut out.
        let playing = d.is_playing();
        let buttons = row![
            widget::action(
                "Turn on",
                btn::quiet,
                Some(Message::Setting(Command::SetTriggerOut(true))),
            ),
            widget::action(
                "Turn off",
                btn::quiet,
                (!playing).then_some(Message::Setting(Command::SetTriggerOut(false))),
            ),
        ]
        .spacing(SP8);
        output
            .rows
            .push(Row::Actions("12V trigger", buttons.into()));
        if playing {
            output.rows.push(Row::Editor(
                tx::small("Stop playback to switch the trigger off.").into(),
            ));
        }
    }

    if supports(SettingType::AudioSettings) {
        let v = app
            .max_volume_drag
            .unwrap_or(status.max_volume.unwrap_or(100).clamp(0, 100) as u8);
        output
            .rows
            .push(nav("Maximum volume", v.to_string(), Detail::MaxVolume));
        if open == Some(Detail::MaxVolume) {
            output.rows.push(Row::Editor(max_volume_editor(v)));
        }
    }
    if supports(SettingType::AudioOutput)
        && let Some(a) = &data.active_output
    {
        if data.sound_cards.len() > 1 {
            // Switch between the sound cards, as the app's output list does.
            let names: Vec<(usize, String)> = data
                .sound_cards
                .iter()
                .enumerate()
                .map(|(i, c)| (i, output_mode_label(&c.mode)))
                .collect();
            let current = data.sound_cards.iter().position(|c| c.mode == a.mode);
            let cards = data.sound_cards.clone();
            let options: Vec<(usize, &str)> = names.iter().map(|(i, n)| (*i, n.as_str())).collect();
            let switch = widget::choice(
                &options,
                current,
                move |i| Message::Setting(Command::SetSoundCardOutput(cards[i].switch_body())),
                control_width,
            );
            output.rows.push(Row::Actions("Output", switch));
        } else {
            output
                .rows
                .push(Row::Value("Output", output_mode_label(&a.mode)));
        }
        if data
            .output_modes
            .iter()
            .any(|m| m == "AUDIO_OUTPUT_BT_SOURCE_MODE")
        {
            output.rows.push(nav(
                "Bluetooth output",
                crate::bluetooth::summary(d),
                Detail::Bluetooth,
            ));
            if open == Some(Detail::Bluetooth) {
                output
                    .rows
                    .push(Row::Editor(crate::bluetooth::editor(app, d)));
            }
        }
    }

    if supports(SettingType::AudioInput) && !data.inputs.is_empty() {
        let mut names: Vec<String> = Vec::new();
        for i in data.inputs.iter().filter(|i| i.enabled()) {
            let n = i
                .source()
                .map(|s| s.label().into_owned())
                .unwrap_or_else(|| i.mode.clone());
            if !names.contains(&n) {
                names.push(n);
            }
        }
        inputs.rows.push(Row::Value("Inputs", names.join(", ")));
    }
    if supports(SettingType::KnobVolumeStep) {
        for (kind, step) in &data.volume_steps {
            inputs.rows.push(nav(
                step_label(*kind),
                step.to_string(),
                Detail::Step(*kind),
            ));
            if open == Some(Detail::Step(*kind)) {
                inputs.rows.push(Row::Editor(step_editor(*kind, *step)));
            }
        }
    }

    if supports(SettingType::NetworkStatus) {
        network.rows.push(Row::Value("Wi-Fi", wifi(status)));
        if let Some(f) = status.wlan_freq.filter(|f| *f > 0 && !status.is_wired()) {
            let band = if f >= 5000 { "5 GHz" } else { "2.4 GHz" };
            network.rows.push(Row::Value("Band", band.into()));
        }
        network
            .rows
            .push(Row::Value("IP address", d.found.ip.to_string()));
    }

    if supports(SettingType::DeviceInfo) {
        if !status.firmware.is_empty() {
            firmware
                .rows
                .push(Row::Value("Version", status.firmware.clone()));
        }
        if let Some(t) = status.temperature_cpu {
            firmware
                .rows
                .push(Row::Value("Processor temperature", format!("{t} °C")));
        }
    }

    // Streaming toggles (AirPlay, Chromecast, Roon…) and firmware updates arrive in M7/M8.
    let sections: Vec<Element<'a, Message>> = [general, output, inputs, network, firmware]
        .into_iter()
        .filter(|s| !s.rows.is_empty())
        .map(section)
        .collect();

    let mut grid = column![].spacing(SP16);
    let mut it = sections.into_iter().peekable();
    while it.peek().is_some() {
        let mut r = row![].spacing(SP16).align_y(Alignment::Start);
        for _ in 0..columns {
            r = r.push(match it.next() {
                Some(s) => container(s).width(Length::FillPortion(1)),
                None => container(Space::new()).width(Length::FillPortion(1)),
            });
        }
        grid = grid.push(r);
    }

    let mut page = column![
        tx::control("Only settings this model supports are shown.").style(tx::muted),
        grid,
    ]
    .spacing(SP16);
    if supports(SettingType::Reboot) {
        page = page.push(restart(app, width));
    }
    page.into()
}

fn section(s: Section<'_>) -> Element<'_, Message> {
    let mut c = column![container(tx::label(s.title)).padding(Padding {
        top: SP16,
        right: dim::PANEL_PAD,
        bottom: SP8,
        left: dim::PANEL_PAD,
    })];
    for r in s.rows {
        c = c.push(rule::horizontal(BORDER).style(rl::line));
        c = c.push(row_view(r));
    }
    container(c).width(Fill).style(cont::panel).into()
}

fn row_view<'a>(r: Row<'a>) -> Element<'a, Message> {
    let line = |label: &'static str, end: Element<'a, Message>| {
        row![tx::body(label).width(Fill), end]
            .spacing(SP12)
            .align_y(Alignment::Center)
    };
    match r {
        // The open row stays highlighted and its chevron points at the editor below.
        Row::Nav(label, value, detail, open) => button(
            container(line(
                label,
                row![
                    tx::body(value).style(tx::muted),
                    icon::icon(
                        if open {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        icon::SMALL
                    )
                    .style(tx::muted),
                ]
                .spacing(SP4)
                .align_y(Alignment::Center)
                .into(),
            ))
            .center_y(Fill),
        )
        .width(Fill)
        .height(dim::SETTINGS_ROW)
        .padding(Padding::from([0.0, dim::PANEL_PAD]))
        .style(if open {
            btn::list_row_open
        } else {
            btn::list_row
        })
        .on_press(Message::SettingsDetail(detail))
        .into(),
        Row::Value(label, value) => container(line(label, tx::body(value).style(tx::muted).into()))
            .center_y(dim::SETTINGS_ROW)
            .padding(Padding::from([0.0, dim::PANEL_PAD]))
            .width(Fill)
            .into(),
        Row::Actions(label, e) => container(line(label, e))
            .center_y(dim::SETTINGS_ROW)
            .padding(Padding::from([0.0, dim::PANEL_PAD]))
            .width(Fill)
            .into(),
        Row::Toggle(label, on, f) => container(line(label, widget::toggle(on, Some(f))))
            .center_y(dim::SETTINGS_ROW)
            .padding(Padding::from([0.0, dim::PANEL_PAD]))
            .width(Fill)
            .into(),
        Row::Editor(e) => container(e)
            .padding(Padding {
                top: SP12,
                right: dim::PANEL_PAD,
                bottom: SP16,
                left: dim::PANEL_PAD,
            })
            .width(Fill)
            .into(),
    }
}

fn rename_editor<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let name = app.rename_text.trim();
    let submit = (!name.is_empty() && name != d.name()).then_some(Message::RenameSubmit);
    row![
        widget::field(d.name(), &app.rename_text)
            .on_input(Message::RenameChanged)
            .on_submit_maybe(submit.clone()),
        widget::action("Rename", btn::secondary, submit),
    ]
    .spacing(SP8)
    .align_y(Alignment::Center)
    .into()
}

fn max_volume_editor(v: u8) -> Element<'static, Message> {
    column![
        widget::with_value(
            slider(0..=100u8, v, Message::MaxVolumeDrag)
                .on_release(Message::MaxVolumeRelease)
                .style(sl::volume),
            v.to_string(),
        ),
        tx::small("The volume never goes above this."),
    ]
    .spacing(SP8)
    .into()
}

/// The WiiM app's standby choices, in seconds (-1 = never).
const STANDBY_CHOICES: [i64; 9] = [30, 120, 300, 900, 1800, 3600, 7200, 14400, -1];

fn standby_editor(secs: i64) -> Element<'static, Message> {
    let mut chips = row![].spacing(SP8);
    let current = if secs <= 0 { -1 } else { secs };
    for s in STANDBY_CHOICES {
        let label = duration(s).unwrap_or_else(|| "Never".into());
        chips = chips.push(widget::chip(
            label,
            s == current,
            Some(Message::Setting(Command::SetStandbyAfter(s))),
        ));
    }
    column![
        chips.wrap().vertical_spacing(SP8),
        tx::small("Goes to standby after this long with nothing playing."),
    ]
    .spacing(SP8)
    .into()
}

fn step_editor(kind: VolumeStepKind, step: u8) -> Element<'static, Message> {
    // Chips, like Standby: ten choices wrap where a segmented control would be cut off.
    let mut chips = row![].spacing(SP8);
    for n in STEP_CHOICES {
        chips = chips.push(widget::chip(
            n.to_string(),
            n == step,
            Some(Message::Setting(Command::SetVolumeStep(kind, n))),
        ));
    }
    column![
        chips.wrap().vertical_spacing(SP8),
        tx::small(format!("Volume change per click ({}).", kind.label())),
    ]
    .spacing(SP8)
    .into()
}

/// "Restart and reset": Restart… and Factory reset…, each asking first.
fn restart(app: &App, width: f32) -> Element<'_, Message> {
    let lead = column![
        tx::body("Restart and reset"),
        tx::small("A factory reset erases network, presets and EQ."),
    ]
    .width(Fill);
    let actions: Element<'_, Message> = match app.confirm {
        Some(Confirm::Restart) => widget::confirm(
            "Restart this room?",
            "Restart",
            Message::ConfirmYes,
            Message::ConfirmNo,
        ),
        Some(Confirm::FactoryReset) => widget::confirm(
            "Erase all settings, including Wi-Fi?",
            "Factory reset",
            Message::ConfirmYes,
            Message::ConfirmNo,
        ),
        _ => row![
            widget::action(
                "Restart…",
                btn::secondary,
                Some(Message::AskConfirm(Confirm::Restart))
            ),
            widget::action(
                "Factory reset…",
                btn::danger,
                Some(Message::AskConfirm(Confirm::FactoryReset))
            ),
        ]
        .spacing(SP8)
        .into(),
    };
    // Side by side when there is room, else the buttons go under the text.
    let body: Element<'_, Message> = if width >= 2.0 * dim::SETTINGS_PANEL_MIN + SP16 {
        row![lead, actions]
            .spacing(SP12)
            .align_y(Alignment::Center)
            .into()
    } else {
        column![lead, actions].spacing(SP12).into()
    };
    container(body)
        .padding(Padding::from([SP12, dim::PANEL_PAD]))
        .width(Fill)
        .style(cont::panel)
        .into()
}
