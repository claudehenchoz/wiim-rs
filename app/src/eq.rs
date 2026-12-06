//! The EQ page: per-source graphic (10-band) and parametric (12-band) EQ, presets, balance,
//! and import/export through the clipboard (wiim-rs JSON or AutoEQ `ParametricEQ.txt`).

use crate::app::{App, Device, Message};
use iced::widget::{
    button, canvas, column, container, pick_list, row, slider, text, text_input, toggler,
    vertical_slider,
};
use iced::{
    Alignment, Color, Element, Fill, Length, Point, Rectangle, Renderer, Task, Theme, mouse,
};
use std::time::Duration;
use wiim_proto::eq::{
    EqCommand, EqExport, EqParam, EqPlugin, EqPresetList, EqState, FREQ_RANGE, GAIN_RANGE, PeqBand,
    PeqMode, Q_RANGE, graphic_band_label, parse_import, total_response_db,
};
use wiim_proto::{Client, Command, PlaySource};

#[derive(Debug, Clone)]
pub struct EqData {
    /// Firmware source name (`wifi`, `bluetooth`, `line-in`, …).
    pub source: String,
    /// The plugin shown and edited.
    pub plugin: EqPlugin,
    /// EQ is on for this source with `plugin`.
    pub on: bool,
    pub state: EqState,
    /// Local copies the sliders edit; written on release.
    pub geq: Vec<(String, f64)>,
    pub peq: Vec<PeqBand>,
    pub presets: EqPresetList,
    pub has_parametric: bool,
    pub balance: Option<f32>,
}

#[derive(Debug, Clone)]
pub enum EqMsg {
    Loaded(String, Box<Result<EqData, String>>),
    Source(EqSource),
    Plugin(EqPlugin),
    Toggle(bool),
    Preset(String),
    GraphicDrag(usize, f64),
    GraphicRelease(usize),
    PeqMode(usize, PeqMode),
    PeqFreq(usize, f64),
    PeqQ(usize, f64),
    PeqGain(usize, f64),
    PeqRelease(usize),
    BalanceDrag(f32),
    BalanceRelease,
    SaveName(String),
    Save,
    AskDelete,
    Delete(bool),
    Export,
    Import,
    Imported(Option<String>),
    Done(String, Result<(), String>),
}

/// A source in the EQ source picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqSource(pub PlaySource);

impl std::fmt::Display for EqSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            PlaySource::Network => f.write_str("Wi-Fi & streaming"),
            s => f.write_str(&s.label()),
        }
    }
}

/// Sources with their own EQ on this device.
fn sources(d: &Device) -> Vec<EqSource> {
    let mut v: Vec<EqSource> = d
        .inputs
        .iter()
        .filter(|s| s.switch_token().is_some())
        .map(|s| EqSource(*s))
        .collect();
    if v.is_empty() {
        v.push(EqSource(PlaySource::Network));
    }
    v
}

fn token(s: PlaySource) -> &'static str {
    s.switch_token().unwrap_or("wifi")
}

async fn load_once(
    client: &Client,
    source: &str,
    prefer: Option<EqPlugin>,
) -> Result<EqData, String> {
    let (g, p, balance) = tokio::join!(
        client.eq_state(source, EqPlugin::Graphic),
        client.eq_state(source, EqPlugin::Parametric),
        client.balance(),
    );
    let g = g.map_err(|e| e.to_string())?;
    let p = p.ok();
    let plugin = if g.is_on() {
        EqPlugin::Graphic
    } else if p.as_ref().is_some_and(EqState::is_on) {
        EqPlugin::Parametric
    } else {
        prefer
            .filter(|x| *x == EqPlugin::Graphic || p.is_some())
            .unwrap_or(EqPlugin::Graphic)
    };
    let has_parametric = p.is_some();
    let state = match (plugin, p) {
        (EqPlugin::Parametric, Some(p)) => p,
        _ => g,
    };
    let presets = client.eq_presets(plugin).await.unwrap_or_default();
    Ok(EqData {
        source: source.to_string(),
        plugin,
        on: state.is_on(),
        geq: state.graphic_bands(),
        peq: state.parametric_bands(),
        state,
        presets,
        has_parametric,
        balance: balance.ok(),
    })
}

/// The DSP restarts after some changes and the device stops answering for a moment, so retry.
async fn load(
    client: Client,
    source: String,
    prefer: Option<EqPlugin>,
    delay: u64,
) -> Result<EqData, String> {
    tokio::time::sleep(Duration::from_millis(delay)).await;
    match load_once(&client, &source, prefer).await {
        Ok(d) => Ok(d),
        Err(_) => {
            tokio::time::sleep(Duration::from_millis(800)).await;
            load_once(&client, &source, prefer).await
        }
    }
}

fn freq_to_pos(f: f64) -> f64 {
    (f / FREQ_RANGE.0).ln() / (FREQ_RANGE.1 / FREQ_RANGE.0).ln()
}
fn pos_to_freq(p: f64) -> f64 {
    FREQ_RANGE.0 * (FREQ_RANGE.1 / FREQ_RANGE.0).powf(p)
}
fn q_to_pos(q: f64) -> f64 {
    (q / Q_RANGE.0).ln() / (Q_RANGE.1 / Q_RANGE.0).ln()
}
fn pos_to_q(p: f64) -> f64 {
    Q_RANGE.0 * (Q_RANGE.1 / Q_RANGE.0).powf(p)
}

fn fmt_freq(f: f64) -> String {
    if f >= 1000.0 {
        format!("{:.1} kHz", f / 1000.0)
    } else {
        format!("{f:.0} Hz")
    }
}

impl App {
    /// Load EQ for the selected device, picking a sensible source on first use.
    pub(crate) fn eq_open(&mut self) -> Task<Message> {
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let list = sources(d);
        let current = self
            .eq_source
            .filter(|s| list.contains(s))
            .unwrap_or_else(|| {
                let playing = d.player.as_ref().map(|p| p.source());
                list.iter()
                    .copied()
                    .find(|s| Some(s.0) == playing)
                    .unwrap_or(list[0])
            });
        self.eq_source = Some(current);
        self.eq_reload(0)
    }

    fn eq_reload(&self, delay: u64) -> Task<Message> {
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let (id, client) = (d.id(), d.client.clone());
        let source = token(self.eq_source.map(|s| s.0).unwrap_or(PlaySource::Network)).to_string();
        let prefer = self.eq_prefer;
        Task::perform(load(client, source, prefer, delay), move |r| {
            Message::Eq(EqMsg::Loaded(id.clone(), Box::new(r)))
        })
    }

    fn eq_write(&self, cmds: Vec<Command>) -> Task<Message> {
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let (id, client) = (d.id(), d.client.clone());
        Task::perform(
            async move {
                for c in cmds {
                    client.exec(&c).await.map_err(|e| e.to_string())?;
                }
                Ok(())
            },
            move |r| Message::Eq(EqMsg::Done(id.clone(), r)),
        )
    }

    fn eq_data_mut(&mut self) -> Option<&mut EqData> {
        let id = self.selected.clone()?;
        self.devices.iter_mut().find(|d| d.id() == id)?.eq.as_mut()
    }

    pub(crate) fn update_eq(&mut self, msg: EqMsg) -> Task<Message> {
        let data = self.selected_device().and_then(|d| d.eq.clone());
        let src = data.as_ref().map(|e| e.source.clone()).unwrap_or_default();
        let plugin = data.as_ref().map(|e| e.plugin).unwrap_or(EqPlugin::Graphic);
        let eq = |c: EqCommand| Command::Eq(c);
        match msg {
            EqMsg::Loaded(id, result) => {
                match *result {
                    Ok(e) => {
                        if let Some(d) = self.devices.iter_mut().find(|d| d.id() == id) {
                            d.eq = Some(e);
                        }
                    }
                    Err(e) => self.status_line = Some(format!("EQ: {e}")),
                }
                Task::none()
            }
            EqMsg::Source(s) => {
                self.eq_source = Some(s);
                self.eq_confirm_delete = false;
                self.eq_reload(0)
            }
            EqMsg::Plugin(p) => {
                self.eq_prefer = Some(p);
                if data.as_ref().is_some_and(|e| e.on) {
                    self.eq_write(vec![eq(EqCommand::On {
                        source: src,
                        plugin: p,
                    })])
                } else {
                    self.eq_reload(0)
                }
            }
            EqMsg::Toggle(on) => {
                if let Some(e) = self.eq_data_mut() {
                    e.on = on;
                }
                let c = if on {
                    EqCommand::On {
                        source: src,
                        plugin,
                    }
                } else {
                    EqCommand::Off {
                        source: src,
                        plugin,
                    }
                };
                self.eq_write(vec![eq(c)])
            }
            EqMsg::Preset(name) => {
                self.eq_confirm_delete = false;
                self.eq_write(vec![eq(EqCommand::Load {
                    source: src,
                    plugin,
                    name,
                })])
            }
            EqMsg::GraphicDrag(i, v) => {
                if let Some((_, g)) = self.eq_data_mut().and_then(|e| e.geq.get_mut(i)) {
                    *g = (v * 2.0).round() / 2.0;
                }
                Task::none()
            }
            EqMsg::GraphicRelease(i) => {
                let Some((name, value)) = data.and_then(|e| e.geq.get(i).cloned()) else {
                    return Task::none();
                };
                self.eq_write(vec![eq(EqCommand::SetParams {
                    source: src,
                    plugin: EqPlugin::Graphic,
                    params: vec![EqParam {
                        param_name: name,
                        value,
                    }],
                })])
            }
            EqMsg::PeqMode(i, m) => {
                if let Some(b) = self.eq_data_mut().and_then(|e| e.peq.get_mut(i)) {
                    b.mode = m;
                }
                self.update_eq(EqMsg::PeqRelease(i))
            }
            EqMsg::PeqFreq(i, p) => {
                if let Some(b) = self.eq_data_mut().and_then(|e| e.peq.get_mut(i)) {
                    let f = pos_to_freq(p);
                    b.freq = if f < 1000.0 {
                        f.round()
                    } else {
                        (f / 10.0).round() * 10.0
                    };
                }
                Task::none()
            }
            EqMsg::PeqQ(i, p) => {
                if let Some(b) = self.eq_data_mut().and_then(|e| e.peq.get_mut(i)) {
                    b.q = (pos_to_q(p) * 100.0).round() / 100.0;
                }
                Task::none()
            }
            EqMsg::PeqGain(i, g) => {
                if let Some(b) = self.eq_data_mut().and_then(|e| e.peq.get_mut(i)) {
                    b.gain = (g * 10.0).round() / 10.0;
                }
                Task::none()
            }
            EqMsg::PeqRelease(i) => {
                let Some(b) = self
                    .selected_device()
                    .and_then(|d| d.eq.as_ref())
                    .and_then(|e| e.peq.get(i).copied())
                else {
                    return Task::none();
                };
                self.eq_write(vec![eq(EqCommand::SetParams {
                    source: src,
                    plugin: EqPlugin::Parametric,
                    params: b.params(i),
                })])
            }
            EqMsg::BalanceDrag(b) => {
                self.balance_drag = Some((b * 20.0).round() / 20.0);
                Task::none()
            }
            EqMsg::BalanceRelease => {
                let Some(b) = self.balance_drag.take() else {
                    return Task::none();
                };
                if let Some(e) = self.eq_data_mut() {
                    e.balance = Some(b);
                }
                self.eq_write(vec![Command::SetBalance(b)])
            }
            EqMsg::SaveName(s) => {
                self.eq_save_name = s;
                Task::none()
            }
            EqMsg::Save => {
                let name = self.eq_save_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                self.eq_save_name.clear();
                self.status_line = Some(format!("Saved EQ preset “{name}”"));
                self.eq_write(vec![eq(EqCommand::Save {
                    source: src,
                    plugin,
                    name,
                })])
            }
            EqMsg::AskDelete => {
                self.eq_confirm_delete = true;
                Task::none()
            }
            EqMsg::Delete(yes) => {
                self.eq_confirm_delete = false;
                let Some(name) = data.map(|e| e.state.name).filter(|_| yes) else {
                    return Task::none();
                };
                self.status_line = Some(format!("Deleted EQ preset “{name}”"));
                self.eq_write(vec![eq(EqCommand::Delete { plugin, name })])
            }
            EqMsg::Export => {
                let Some(e) = data else {
                    return Task::none();
                };
                let mut state = e.state.clone();
                state.bands = match e.plugin {
                    EqPlugin::Graphic => e
                        .geq
                        .iter()
                        .map(|(n, v)| EqParam {
                            param_name: n.clone(),
                            value: *v,
                        })
                        .collect(),
                    EqPlugin::Parametric => e
                        .peq
                        .iter()
                        .enumerate()
                        .flat_map(|(i, b)| b.params(i))
                        .collect(),
                };
                let text = serde_json::to_string_pretty(&EqExport::from_state(&state, e.plugin))
                    .unwrap_or_default();
                self.status_line = Some("Copied the EQ curve to the clipboard".into());
                iced::clipboard::write(text)
            }
            EqMsg::Import => iced::clipboard::read().map(|t| Message::Eq(EqMsg::Imported(t))),
            EqMsg::Imported(text) => {
                let Some(text) = text else {
                    self.status_line = Some("The clipboard is empty".into());
                    return Task::none();
                };
                match parse_import(&text) {
                    Ok((p, params)) => {
                        if p == EqPlugin::Parametric
                            && !data.as_ref().is_some_and(|e| e.has_parametric)
                        {
                            self.status_line = Some("This device has no parametric EQ".into());
                            return Task::none();
                        }
                        self.eq_prefer = Some(p);
                        self.status_line = Some("Imported the EQ curve from the clipboard".into());
                        self.eq_write(vec![eq(EqCommand::SetParams {
                            source: src,
                            plugin: p,
                            params,
                        })])
                    }
                    Err(e) => {
                        self.status_line = Some(format!("Import failed: {e}"));
                        Task::none()
                    }
                }
            }
            EqMsg::Done(id, result) => {
                if let Err(e) = result {
                    self.status_line = Some(format!("EQ: {e}"));
                }
                if self.selected.as_deref() == Some(id.as_str()) {
                    self.eq_reload(300)
                } else {
                    Task::none()
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// View

const GRAPH_DB: f64 = 15.0;

/// Frequency response plot.
struct Graph {
    bands: Vec<PeqBand>,
    active: bool,
}

impl canvas::Program<Message> for Graph {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pal = theme.extended_palette();
        let (w, h) = (bounds.width, bounds.height);
        let x = |f: f64| (freq_to_pos(f) as f32) * w;
        let y = |db: f64| h / 2.0 - (db / GRAPH_DB) as f32 * (h / 2.0 - 6.0);
        let grid = pal.background.strong.color;
        let label = Color {
            a: 0.7,
            ..pal.background.base.text
        };

        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            let p = canvas::Path::line(Point::new(x(f), 0.0), Point::new(x(f), h));
            frame.stroke(
                &p,
                canvas::Stroke::default().with_color(grid).with_width(1.0),
            );
            frame.fill_text(canvas::Text {
                content: if f >= 1000.0 {
                    format!("{}k", f / 1000.0)
                } else {
                    format!("{f}")
                },
                position: Point::new(x(f) + 3.0, h - 14.0),
                color: label,
                size: 10.0.into(),
                ..Default::default()
            });
        }
        for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            let p = canvas::Path::line(Point::new(0.0, y(db)), Point::new(w, y(db)));
            let width = if db == 0.0 { 1.5 } else { 1.0 };
            frame.stroke(
                &p,
                canvas::Stroke::default().with_color(grid).with_width(width),
            );
            frame.fill_text(canvas::Text {
                content: format!("{db:+}"),
                position: Point::new(3.0, y(db) - 12.0),
                color: label,
                size: 10.0.into(),
                ..Default::default()
            });
        }

        let curve = canvas::Path::new(|b| {
            let n = 240;
            for i in 0..=n {
                let f = pos_to_freq(i as f64 / n as f64);
                let db = total_response_db(&self.bands, f).clamp(-GRAPH_DB, GRAPH_DB);
                let pt = Point::new(x(f), y(db));
                if i == 0 { b.move_to(pt) } else { b.line_to(pt) }
            }
        });
        let color = if self.active {
            pal.primary.base.color
        } else {
            pal.background.strongest.color
        };
        frame.stroke(
            &curve,
            canvas::Stroke::default().with_color(color).with_width(2.5),
        );
        vec![frame.into_geometry()]
    }
}

/// Approximate the 10-band graphic EQ as octave-wide peaks for the plot.
fn graphic_as_peaks(geq: &[(String, f64)]) -> Vec<PeqBand> {
    geq.iter()
        .filter_map(|(name, gain)| {
            let l = graphic_band_label(name);
            let f = match l.strip_suffix('k') {
                Some(k) => k.parse::<f64>().ok()? * 1000.0,
                None => l.parse().ok()?,
            };
            Some(PeqBand {
                mode: PeqMode::Peak,
                freq: f,
                q: 1.41,
                gain: *gain,
            })
        })
        .collect()
}

pub fn view<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let msg = |m: EqMsg| Message::Eq(m);
    let Some(e) = d.eq.as_ref() else {
        return text("Loading EQ…").size(14).into();
    };
    let list = sources(d);
    let selected = app.eq_source.filter(|s| list.contains(s));

    let mut plugins = vec![EqPlugin::Graphic];
    if e.has_parametric {
        plugins.push(EqPlugin::Parametric);
    }
    let header = row![
        text("Source").size(13),
        pick_list(list, selected, move |s| msg(EqMsg::Source(s))).text_size(13),
        pick_list(plugins, Some(e.plugin), move |p| msg(EqMsg::Plugin(p))).text_size(13),
        toggler(e.on)
            .label(if e.on { "On" } else { "Off" })
            .on_toggle(move |on| msg(EqMsg::Toggle(on)))
            .size(18),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // Presets: built-in first, then the user's own.
    let names: Vec<String> = e
        .presets
        .preset
        .iter()
        .chain(&e.presets.custom)
        .map(|p| p.name.clone())
        .collect();
    let current = names.iter().find(|n| **n == e.state.name).cloned();
    let is_custom = e.presets.custom.iter().any(|p| p.name == e.state.name);
    let mut presets = row![
        text("Preset").size(13),
        pick_list(names, current, move |n| msg(EqMsg::Preset(n)))
            .placeholder("Custom")
            .text_size(13),
        text_input("Save current as…", &app.eq_save_name)
            .on_input(move |s| msg(EqMsg::SaveName(s)))
            .on_submit(msg(EqMsg::Save))
            .size(13)
            .width(180),
        button(text("Save").size(13))
            .on_press_maybe((!app.eq_save_name.trim().is_empty()).then_some(msg(EqMsg::Save)))
            .style(button::secondary),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    if is_custom {
        presets = presets.push(if app.eq_confirm_delete {
            Element::from(
                row![
                    text(format!("Delete “{}”?", e.state.name)).size(13),
                    button(text("Delete").size(13))
                        .on_press(msg(EqMsg::Delete(true)))
                        .style(button::danger),
                    button(text("Cancel").size(13))
                        .on_press(msg(EqMsg::Delete(false)))
                        .style(button::secondary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
        } else {
            button(text("Delete").size(13))
                .on_press(msg(EqMsg::AskDelete))
                .style(button::text)
                .into()
        });
    }

    let bands = match e.plugin {
        EqPlugin::Graphic => graphic_as_peaks(&e.geq),
        EqPlugin::Parametric => e.peq.clone(),
    };
    let graph = container(
        canvas(Graph {
            bands,
            active: e.on,
        })
        .width(Fill)
        .height(Length::Fixed(200.0)),
    )
    .padding(4)
    .style(container::bordered_box);

    let editor: Element<'_, Message> = match e.plugin {
        EqPlugin::Graphic => graphic_editor(e),
        EqPlugin::Parametric => parametric_editor(e),
    };

    let io = row![
        button(text("Copy curve").size(13))
            .on_press(msg(EqMsg::Export))
            .style(button::secondary),
        button(text("Paste curve").size(13))
            .on_press(msg(EqMsg::Import))
            .style(button::secondary),
        text("Import accepts wiim-rs JSON or AutoEQ ParametricEQ.txt").size(12),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut page = column![
        header,
        presets,
        graph,
        editor,
        io,
        text(format!(
            "Changes apply to this source immediately{}.",
            if e.on { "" } else { " and switch EQ on" }
        ))
        .size(12),
    ]
    .spacing(14);

    if let Some(b) = e.balance {
        let v = app.balance_drag.unwrap_or(b);
        page = page.push(
            container(
                row![
                    text("Balance").size(13).width(70),
                    text("L").size(12),
                    slider(-1.0..=1.0f32, v, move |b| msg(EqMsg::BalanceDrag(b)))
                        .on_release(msg(EqMsg::BalanceRelease))
                        .step(0.05f32)
                        .width(260),
                    text("R").size(12),
                    text(if v.abs() < 0.001 {
                        "centre".to_string()
                    } else {
                        format!(
                            "{:.0}% {}",
                            v.abs() * 100.0,
                            if v < 0.0 { "left" } else { "right" }
                        )
                    })
                    .size(12),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(12)
            .style(container::rounded_box),
        );
    }
    page.into()
}

fn graphic_editor(e: &EqData) -> Element<'_, Message> {
    let mut sliders = row![].spacing(14).align_y(Alignment::End);
    for (i, (name, gain)) in e.geq.iter().enumerate() {
        sliders = sliders.push(
            column![
                text(format!("{gain:+.1}")).size(11),
                vertical_slider(GAIN_RANGE.0..=GAIN_RANGE.1, *gain, move |v| {
                    Message::Eq(EqMsg::GraphicDrag(i, v))
                })
                .on_release(Message::Eq(EqMsg::GraphicRelease(i)))
                .step(0.5)
                .height(150),
                text(graphic_band_label(name)).size(11),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        );
    }
    container(sliders).padding(12).into()
}

fn parametric_editor(e: &EqData) -> Element<'_, Message> {
    use iced::Length::FillPortion;
    let head = |t: &'static str, w: Length| text(t).size(12).width(w);
    let mut rows = column![
        row![
            head("#", Length::Fixed(20.0)),
            head("Type", Length::Fixed(104.0)),
            head("Frequency", FillPortion(4)),
            head("Q", FillPortion(3)),
            head("Gain", FillPortion(4)),
        ]
        .spacing(10)
    ]
    .spacing(6);
    for (i, b) in e.peq.iter().enumerate() {
        let release = Message::Eq(EqMsg::PeqRelease(i));
        let mut r = row![
            text(format!("{}", i + 1)).size(12).width(20),
            pick_list(PeqMode::ALL, Some(b.mode), move |m| {
                Message::Eq(EqMsg::PeqMode(i, m))
            })
            .text_size(12)
            .width(104),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if b.mode != PeqMode::Off {
            r = r
                .push(
                    row![
                        slider(0.0..=1.0, freq_to_pos(b.freq), move |p| {
                            Message::Eq(EqMsg::PeqFreq(i, p))
                        })
                        .on_release(release.clone())
                        .step(0.001),
                        text(fmt_freq(b.freq)).size(12).width(58),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(FillPortion(4)),
                )
                .push(
                    row![
                        slider(0.0..=1.0, q_to_pos(b.q), move |p| Message::Eq(EqMsg::PeqQ(
                            i, p
                        )))
                        .on_release(release.clone())
                        .step(0.002),
                        text(format!("{:.2}", b.q)).size(12).width(32),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(FillPortion(3)),
                );
            // Low-/high-pass filters have no gain (the app hides it too).
            r = r.push(if b.mode.has_gain() {
                Element::from(
                    row![
                        slider(GAIN_RANGE.0..=GAIN_RANGE.1, b.gain, move |g| {
                            Message::Eq(EqMsg::PeqGain(i, g))
                        })
                        .on_release(release)
                        .step(0.1),
                        text(format!("{:+.1} dB", b.gain)).size(12).width(52),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(FillPortion(4)),
                )
            } else {
                Element::from(text("—").size(12).width(FillPortion(4)))
            });
        }
        rows = rows.push(r);
    }
    container(rows).padding(12).into()
}
