//! The Sound page (`design/screens/Sound.dc.html`): the per-source equaliser (10-band
//! graphic or 12-band parametric) with presets and clipboard import/export (wiim-rs JSON or
//! AutoEQ `ParametricEQ.txt`), then balance.

use crate::app::{App, Device, Message};
use crate::theme::tokens::{BORDER, SP4, SP8, SP12, SP16, SP20, SP24, dim, size};
use crate::theme::{
    button as btn, container as cont, palette, rule as rl, slider as sl, text as tx, widget,
};
use iced::widget::{
    Space, button, canvas, column, container, row, rule, slider, space, text_input,
};
use iced::{
    Alignment, Element, Fill, Length, Padding, Point, Rectangle, Renderer, Task, Theme, mouse,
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
        f.write_str(&self.0.label())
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
        if self.demo {
            return Task::none();
        }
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

    fn eq_write(&mut self, cmds: Vec<Command>) -> Task<Message> {
        if self.demo {
            if let Some(e) = self.eq_data_mut() {
                for c in &cmds {
                    crate::demo::apply_eq(e, c);
                }
            }
            return Task::none();
        }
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
const GRAPH_HEIGHT: f32 = 200.0;

/// Frequency response plot (parametric EQ).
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
        let p = palette(theme);
        let (w, h) = (bounds.width, bounds.height);
        let x = |f: f64| (freq_to_pos(f) as f32) * w;
        let y = |db: f64| h / 2.0 - (db / GRAPH_DB) as f32 * (h / 2.0 - SP8);
        let stroke = |c, width| canvas::Stroke::default().with_color(c).with_width(width);
        let label = |frame: &mut canvas::Frame, content: String, at: Point| {
            frame.fill_text(canvas::Text {
                content,
                position: at,
                color: p.muted,
                size: size::LABEL.into(),
                font: crate::theme::INTER,
                ..Default::default()
            });
        };

        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            frame.stroke(
                &canvas::Path::line(Point::new(x(f), 0.0), Point::new(x(f), h)),
                stroke(p.line, BORDER),
            );
            let text = if f >= 1000.0 {
                format!("{}k", f / 1000.0)
            } else {
                format!("{f}")
            };
            label(&mut frame, text, Point::new(x(f) + SP4, h - SP16));
        }
        for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            let c = if db == 0.0 { p.control } else { p.line };
            frame.stroke(
                &canvas::Path::line(Point::new(0.0, y(db)), Point::new(w, y(db))),
                stroke(c, BORDER),
            );
            label(&mut frame, db_label(db), Point::new(SP4, y(db) - SP16));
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
        let c = if self.active { p.ink } else { p.muted };
        frame.stroke(&curve, stroke(c, dim::RAIL));
        vec![frame.into_geometry()]
    }
}

/// "+3", "−1", "+1.5", "0" (a true minus sign, as in the reference).
fn db_label(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    let n = format!("{}", v.abs());
    if v > 0.0 {
        format!("+{n}")
    } else if v < 0.0 {
        format!("\u{2212}{n}")
    } else {
        "0".into()
    }
}

fn msg(m: EqMsg) -> Message {
    Message::Eq(m)
}

pub fn view<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let Some(e) = d.eq.as_ref() else {
        return tx::body("Loading the equaliser…").style(tx::muted).into();
    };
    let mut page = column![equaliser(app, d, e)].spacing(SP16);
    if let Some(b) = e.balance {
        // The reference pairs Balance with Tone (bass, treble, loudness). Neither test
        // device reports tone controls, so Tone stays hidden until M7.
        page = page.push(
            row![
                container(balance(app.balance_drag.unwrap_or(b))).width(Length::FillPortion(1)),
                Space::new().width(Length::FillPortion(1)),
            ]
            .spacing(SP16),
        );
    }
    page.into()
}

fn equaliser<'a>(app: &'a App, d: &'a Device, e: &'a EqData) -> Element<'a, Message> {
    let list = sources(d);
    // The source the loaded EQ belongs to.
    let selected = list
        .iter()
        .copied()
        .find(|s| token(s.0) == e.source)
        .or(app.eq_source.filter(|s| list.contains(s)));

    let mut header = row![tx::panel_title("Equaliser").width(Fill)]
        .spacing(SP16)
        .align_y(Alignment::Center);
    if e.has_parametric {
        header = header.push(widget::segmented(
            &[
                (EqPlugin::Graphic, "Graphic"),
                (EqPlugin::Parametric, "Parametric"),
            ],
            Some(e.plugin),
            |p| msg(EqMsg::Plugin(p)),
        ));
    }
    header = header
        .push(tx::control("Applies to").style(tx::muted))
        .push(widget::picker(list, selected, |s| msg(EqMsg::Source(s))))
        .push(widget::toggle(e.on, Some(|on| msg(EqMsg::Toggle(on)))));

    let editor: Element<'_, Message> = match e.plugin {
        EqPlugin::Graphic => graphic_editor(e),
        EqPlugin::Parametric => parametric_editor(e),
    };

    container(
        column![
            header,
            presets(e),
            editor,
            rule::horizontal(BORDER).style(rl::line),
            tools(app, e),
        ]
        .spacing(SP24),
    )
    .padding(SP24)
    .width(Fill)
    .style(cont::panel)
    .into()
}

/// Built-in presets first, then the user's own, as chips.
fn presets(e: &EqData) -> Element<'_, Message> {
    let mut r = row![].spacing(SP8);
    for p in e.presets.preset.iter().chain(&e.presets.custom) {
        let on = p.name == e.state.name;
        let label = if on {
            tx::control(p.name.clone()).font(crate::theme::INTER_MEDIUM)
        } else {
            tx::control(p.name.clone())
        };
        r = r.push(
            button(container(label).center_y(Fill))
                .height(crate::theme::tokens::HIT)
                .padding(Padding::from([0.0, SP16]))
                .style(btn::chip(on))
                .on_press(msg(EqMsg::Preset(p.name.clone()))),
        );
    }
    r.wrap().vertical_spacing(SP8).into()
}

fn graphic_editor(e: &EqData) -> Element<'_, Message> {
    // +12 / 0 / −12, level with the top, middle and bottom of the faders.
    let scale = column![
        tx::caption("+12"),
        space::vertical(),
        tx::caption("0"),
        space::vertical(),
        tx::caption(db_label(GAIN_RANGE.0)),
    ]
    .align_x(Alignment::End)
    .width(dim::FADER_SCALE)
    .height(dim::FADER_HEIGHT);
    let scale = container(scale).padding(Padding {
        top: dim::FADER_VALUE + SP8,
        ..Padding::ZERO
    });

    let mut faders = row![].spacing(SP4);
    for (i, (name, gain)) in e.geq.iter().enumerate() {
        faders = faders.push(
            column![
                container(
                    tx::control(db_label(*gain))
                        .size(size::SMALL)
                        .font(crate::theme::INTER_MEDIUM)
                )
                .center_x(Fill)
                .height(dim::FADER_VALUE),
                widget::fader(
                    GAIN_RANGE.0 as f32..=GAIN_RANGE.1 as f32,
                    *gain as f32,
                    move |v| msg(EqMsg::GraphicDrag(i, v as f64)),
                    Some(msg(EqMsg::GraphicRelease(i))),
                ),
                tx::small(graphic_band_label(name)),
            ]
            .spacing(SP8)
            .align_x(Alignment::Center)
            .width(Length::FillPortion(1)),
        );
    }
    row![scale, faders].spacing(SP12).into()
}

fn parametric_editor(e: &EqData) -> Element<'_, Message> {
    use iced::Length::FillPortion;
    let graph = canvas(Graph {
        bands: e.peq.clone(),
        active: e.on,
    })
    .width(Fill)
    .height(GRAPH_HEIGHT);

    let head = |t: &'static str| tx::caption(t);
    let mut rows = column![
        row![
            container(head("#")).width(SP20),
            container(head("Type")).width(dim::PEQ_TYPE),
            container(head("Frequency")).width(FillPortion(4)),
            container(head("Q")).width(FillPortion(3)),
            container(head("Gain")).width(FillPortion(4)),
        ]
        .spacing(SP12)
    ]
    .spacing(SP4);
    let value_slider = |s: Element<'static, Message>, value: String, w: f32, portion: u16| {
        row![s, widget::number(tx::small(value), w)]
            .spacing(SP8)
            .align_y(Alignment::Center)
            .width(FillPortion(portion))
    };
    for (i, b) in e.peq.iter().enumerate() {
        let release = msg(EqMsg::PeqRelease(i));
        let mut r = row![
            container(tx::small((i + 1).to_string())).width(SP20),
            container(widget::picker(
                PeqMode::ALL.to_vec(),
                Some(b.mode),
                move |m| { msg(EqMsg::PeqMode(i, m)) }
            ))
            .width(dim::PEQ_TYPE),
        ]
        .spacing(SP12)
        .align_y(Alignment::Center);
        if b.mode != PeqMode::Off {
            r = r
                .push(value_slider(
                    slider(0.0..=1.0, freq_to_pos(b.freq), move |p| {
                        msg(EqMsg::PeqFreq(i, p))
                    })
                    .on_release(release.clone())
                    .step(0.001)
                    .style(sl::seek)
                    .into(),
                    fmt_freq(b.freq),
                    dim::NUMBER + SP16,
                    4,
                ))
                .push(value_slider(
                    slider(0.0..=1.0, q_to_pos(b.q), move |p| msg(EqMsg::PeqQ(i, p)))
                        .on_release(release.clone())
                        .step(0.002)
                        .style(sl::seek)
                        .into(),
                    format!("{:.2}", b.q),
                    dim::NUMBER,
                    3,
                ));
            // Low- and high-pass filters have no gain (the app hides it too).
            r = r.push(if b.mode.has_gain() {
                value_slider(
                    slider(GAIN_RANGE.0..=GAIN_RANGE.1, b.gain, move |g| {
                        msg(EqMsg::PeqGain(i, g))
                    })
                    .on_release(release)
                    .step(0.1)
                    .style(sl::seek)
                    .into(),
                    format!("{} dB", db_label(b.gain)),
                    dim::NUMBER + SP8,
                    4,
                )
            } else {
                row![tx::small("—")].width(FillPortion(4))
            });
        }
        rows = rows.push(r);
    }
    column![graph, rows].spacing(SP24).into()
}

/// Save the curve as a preset, delete a custom preset, and copy or paste the curve.
fn tools<'a>(app: &'a App, e: &'a EqData) -> Element<'a, Message> {
    let mut r = row![
        container(
            text_input("Save current as…", &app.eq_save_name)
                .on_input(|s| msg(EqMsg::SaveName(s)))
                .on_submit(msg(EqMsg::Save))
                .size(size::CONTROL)
                .padding(SP12)
                .style(crate::theme::text_input::field),
        )
        .width(dim::SAVE_FIELD),
        widget::action(
            "Save",
            btn::secondary,
            (!app.eq_save_name.trim().is_empty()).then_some(msg(EqMsg::Save)),
        ),
    ]
    .spacing(SP8)
    .align_y(Alignment::Center);

    if e.presets.custom.iter().any(|p| p.name == e.state.name) {
        r = r.push(if app.eq_confirm_delete {
            Element::from(
                row![
                    tx::control(format!("Delete “{}”?", e.state.name)),
                    widget::action("Delete", btn::danger, Some(msg(EqMsg::Delete(true)))),
                    widget::action("Cancel", btn::quiet, Some(msg(EqMsg::Delete(false)))),
                ]
                .spacing(SP8)
                .align_y(Alignment::Center),
            )
        } else {
            widget::action("Delete preset", btn::quiet, Some(msg(EqMsg::AskDelete))).into()
        });
    }

    r.push(space::horizontal())
        .push(widget::action(
            "Copy curve",
            btn::quiet,
            Some(msg(EqMsg::Export)),
        ))
        .push(widget::action(
            "Paste curve",
            btn::quiet,
            Some(msg(EqMsg::Import)),
        ))
        .into()
}

fn balance(v: f32) -> Element<'static, Message> {
    container(
        column![
            tx::label("Balance"),
            row![
                tx::control("L").style(tx::muted),
                widget::centred_slider(
                    -1.0..=1.0,
                    v,
                    0.05,
                    |b| msg(EqMsg::BalanceDrag(b)),
                    msg(EqMsg::BalanceRelease),
                ),
                tx::control("R").style(tx::muted),
            ]
            .spacing(SP16)
            .align_y(Alignment::Center),
        ]
        .spacing(SP16),
    )
    .padding(Padding::from([SP20, SP24]))
    .width(Fill)
    .style(cont::outlined_panel)
    .into()
}
