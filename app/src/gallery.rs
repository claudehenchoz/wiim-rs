//! The component gallery (`--screen gallery`, `--screenshot gallery`).
//!
//! The left page reproduces `design/screens/Tokens.dc.html` from the live tokens. The right
//! page shows every styled widget, interactive, plus every button style in every state.
//! Update it whenever a style function or composite widget changes.

use crate::fmt;
use crate::theme::tokens::{
    self, BORDER, HIT, Palette, RADIUS, SP4, SP8, SP12, SP16, SP20, SP24, SP40, dim, size,
};
use crate::theme::{button as btn, container as cont, slider as sl, text, widget};
use iced::widget::button::Status;
use iced::widget::tooltip::Position;
use iced::widget::{Space, button, column, container, row, rule, scrollable, slider, space};
use iced::{Alignment, Color, Element, Length, Padding};

// Column widths from the reference, on the 4 px grid.
const NAME_W: f32 = SP40 * 2.0 + SP8; // 88
const HEX_W: f32 = SP40 + tokens::SP32; // 72
const TYPE_W: f32 = SP40 * 2.0 + SP16; // 96
const STATE_W: f32 = tokens::SP32 * 2.0; // 64

/// Size of one gallery page (the reference is 1280 × 1000).
pub const PAGE: (f32, f32) = (1280.0, 1120.0);

#[derive(Debug, Clone)]
pub enum Msg {
    Volume(f32),
    Seek(f32),
    Fader(usize, f32),
    Dial(f32),
    Toggle(usize, bool),
    Input(usize),
    Tab(usize),
    Row(usize),
    Chip(usize),
    Balance(f32),
    Source(&'static str),
    Noop,
}

#[derive(Debug, Clone)]
pub struct State {
    volume: f32,
    seek: f32,
    faders: [f32; 5],
    dial: f32,
    toggles: [bool; 2],
    input: usize,
    tab: usize,
    row: usize,
    chip: usize,
    balance: f32,
    source: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            volume: 32.0,
            seek: 64.0,
            faders: [3.0, 1.5, 0.0, -2.0, -4.5],
            dial: 0.32,
            toggles: [true, false],
            input: 0,
            tab: 0,
            row: 1,
            chip: 0,
            balance: 0.0,
            source: "Wi-Fi",
        }
    }
}

impl State {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Volume(v) => self.volume = v,
            Msg::Seek(v) => self.seek = v,
            Msg::Fader(i, v) => self.faders[i] = v,
            Msg::Dial(v) => self.dial = v,
            Msg::Toggle(i, v) => self.toggles[i] = v,
            Msg::Input(i) => self.input = i,
            Msg::Tab(i) => self.tab = i,
            Msg::Row(i) => self.row = i,
            Msg::Chip(i) => self.chip = i,
            Msg::Balance(b) => self.balance = b,
            Msg::Source(s) => self.source = s,
            Msg::Noop => {}
        }
    }
}

const SEEK_LEN: f32 = 215.0;

pub fn view(s: &State) -> Element<'_, Msg> {
    let pages = row![page(tokens_page()), page(components_page(s)),];
    scrollable(pages)
        .style(crate::theme::scrollable::thin)
        .direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn page<'a>(content: Element<'a, Msg>) -> Element<'a, Msg> {
    container(content)
        .width(PAGE.0)
        .height(PAGE.1)
        .padding(Padding::from([SP40, SP40 + SP16]))
        .style(cont::ground)
        .into()
}

fn hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn mono<'a>(s: String) -> iced::widget::Text<'a> {
    iced::widget::text(s)
        .size(size::SMALL)
        .font(crate::theme::MONO)
        .style(text::ink_2)
}

// ---- left page: Tokens.dc.html ------------------------------------------------------

fn tokens_page<'a>() -> Element<'a, Msg> {
    let header = row![
        column![
            text::title("Tokens"),
            text::body("One source of truth for theme::tokens. Views never use a raw value.")
                .style(text::muted),
        ]
        .spacing(SP4),
        space::horizontal(),
        text::small("Inter · 4 px grid · one accent"),
    ]
    .align_y(Alignment::End);

    let code = container(
        iced::widget::text(
            "// theme/tokens.rs — one place, light and dark\n\
             pub struct Palette { pub ground: Color, pub surface: Color, pub raised: Color, pub line: Color,\n    \
             pub control: Color, pub ink: Color, pub ink_2: Color, pub muted: Color, pub accent: Color, pub danger: Color }\n\
             pub const SPACE: [f32; 9] = [4., 8., 12., 16., 20., 24., 28., 32., 40.];\n\
             pub const RADIUS: Radii = Radii { fader: 3., control: 6., panel: 10. };",
        )
        .font(crate::theme::MONO)
        .size(size::SMALL)
        .line_height(1.7),
    )
    .width(Length::Fill)
    .padding(Padding::from([SP20, SP24]))
    .style(cont::code);

    column![
        header,
        row![colours(), type_and_states()].spacing(SP40),
        code
    ]
    .spacing(SP24)
    .into()
}

fn colours<'a>() -> Element<'a, Msg> {
    type Pick = fn(&Palette) -> Color;
    let entries: [(&str, Pick, &str); 10] = [
        ("ground", |p| p.ground, "Window background"),
        ("surface", |p| p.surface, "Panels, cards, keys"),
        ("raised", |p| p.raised, "Selected row, hover"),
        ("line", |p| p.line, "Dividers, panel borders"),
        ("control", |p| p.control, "Control outlines, tracks"),
        ("ink", |p| p.ink, "Text, thumbs, selected"),
        ("ink-2", |p| p.ink_2, "Secondary actions"),
        ("muted", |p| p.muted, "Captions, labels (4.5:1)"),
        ("accent", |p| p.accent, "Play, on, live — nothing else"),
        ("danger", |p| p.danger, "Destructive confirmations"),
    ];
    let swatch = |c: Color| {
        container(Space::new())
            .width(tokens::SP28)
            .height(tokens::SP28)
            .style(cont::swatch(c))
    };
    let mut col = column![text::label("Colour — light / dark")].spacing(SP12);
    for (name, pick, usage) in entries {
        let (l, d) = (pick(&tokens::LIGHT), pick(&tokens::DARK));
        col = col.push(
            row![
                text::control(name)
                    .font(crate::theme::INTER_MEDIUM)
                    .width(NAME_W),
                swatch(l),
                mono(hex(l)).width(HEX_W),
                swatch(d),
                mono(hex(d)).width(HEX_W),
                text::small(usage),
            ]
            .spacing(SP12)
            .align_y(Alignment::Center),
        );
    }
    col.width(Length::FillPortion(1)).into()
}

fn type_and_states<'a>() -> Element<'a, Msg> {
    let spec = |name: &'a str, sample: Element<'a, Msg>| {
        row![text::small(name).width(TYPE_W), sample]
            .spacing(SP16)
            .align_y(Alignment::End)
    };
    let types = column![
        text::label("Type"),
        spec("Display 40", text::display("1/1").into()),
        spec("Title 28", text::title("Living room").into()),
        spec("Heading 18", text::heading("Current group").into()),
        spec(
            "Body 14",
            text::body("Only settings this model supports are shown.").into()
        ),
        spec("Small 12", text::small("4:12 · 192.168.1.42").into()),
        spec("Label 11", text::label("Up next").into()),
    ]
    .spacing(SP8);

    // Spacing bars, a divider, then the radius scale.
    let mut scale = row![].spacing(SP12).align_y(Alignment::End);
    for s in tokens::SPACE {
        scale = scale.push(
            column![
                container(Space::new())
                    .width(SP16)
                    .height(s)
                    .style(cont::bar),
                text::caption(format!("{s}")),
            ]
            .spacing(SP4)
            .align_x(Alignment::Center),
        );
    }
    scale = scale.push(
        container(
            container(Space::new())
                .width(BORDER)
                .height(SP40)
                .style(cont::divider),
        )
        .padding(Padding::from([0.0, SP8])),
    );
    for (r, name) in [
        (RADIUS.fader, "3"),
        (RADIUS.control, "6"),
        (RADIUS.panel, "10"),
        (SP40 / 2.0, "full"),
    ] {
        scale = scale.push(
            column![
                container(Space::new())
                    .width(SP40)
                    .height(SP40)
                    .style(cont::outline(r)),
                text::caption(name),
            ]
            .spacing(SP4)
            .align_x(Alignment::Center),
        );
    }
    let spacing = column![text::label("Spacing and radius"), scale].spacing(SP12);

    let states = column![
        text::label("Button states"),
        row![
            forced("Active", Status::Active, false),
            forced("Hovered", Status::Hovered, false),
            forced("Pressed", Status::Pressed, false),
            forced("Focused", Status::Active, true),
            forced("Disabled", Status::Disabled, false),
        ]
    ]
    .spacing(SP8);

    let motion = column![
        text::label("Motion"),
        text::control(
            "Cover art fades in over 180 ms · no bounce, no spring. Hover and press change 
             at once. Volume, seek and faders follow the pointer directly."
        )
        .style(text::ink_2)
        .line_height(1.6),
    ]
    .spacing(SP8);

    column![types, spacing, states, motion]
        .spacing(SP20)
        .width(Length::FillPortion(1))
        .into()
}

/// A "Restart" button drawn in a fixed state, with its caption. Every button sits in the
/// same 4 px frame so the focus ring doesn't shift the row.
fn forced<'a>(caption: &'a str, status: Status, focused: bool) -> Element<'a, Msg> {
    let b = widget::action(
        "Restart",
        move |t, _| btn::secondary(t, status),
        Some(Msg::Noop),
    );
    let framed: Element<'a, Msg> = if focused {
        widget::focus(b)
    } else {
        container(b).padding(tokens::FOCUS * 2.0).into()
    };
    column![framed, text::caption(caption)]
        .spacing(SP4)
        .align_x(Alignment::Center)
        .into()
}

// ---- right page: components ---------------------------------------------------------

fn components_page(s: &State) -> Element<'_, Msg> {
    let header = column![
        text::title("Components"),
        text::body("Every widget in the mapping table, live. Drag, scroll and click them.")
            .style(text::muted),
    ]
    .spacing(SP8);

    let left = column![
        section("Volume, seek and balance", sliders(s)),
        section(
            "Segmented control and picker",
            row![
                widget::segmented(
                    &[
                        (0, "Wi-Fi"),
                        (1, "Bluetooth"),
                        (2, "Line in"),
                        (3, "Optical")
                    ],
                    Some(s.input),
                    Msg::Input,
                ),
                widget::picker(
                    vec!["Wi-Fi", "Bluetooth", "Line in", "Optical"],
                    Some(s.source),
                    Msg::Source
                ),
            ]
            .spacing(SP16)
            .align_y(Alignment::Center),
        ),
        section("Toggle", toggles(s)),
        section(
            "Tabs",
            widget::tabs(
                &[(0, "Now playing"), (1, "Sound"), (2, "Settings")],
                s.tab,
                Msg::Tab,
            ),
        ),
        section("List in a panel", list(s)),
    ]
    .spacing(SP24)
    .width(Length::FillPortion(1));

    let right = column![
        section("EQ faders and dial", faders(s)),
        section("Keys, chips and transport", keys(s)),
        section("Field, notes and confirmation", feedback()),
    ]
    .spacing(SP24)
    .width(Length::FillPortion(1));

    column![
        header,
        row![left, right].spacing(SP40),
        section("Button styles × states", matrix()),
    ]
    .spacing(SP24)
    .into()
}

fn section<'a>(title: &str, body: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    column![text::label(title), body.into()]
        .spacing(SP12)
        .into()
}

fn sliders(s: &State) -> Element<'_, Msg> {
    let volume = row![
        column![
            slider(0.0..=100.0, s.volume, Msg::Volume).style(sl::volume),
            widget::ticks(),
        ]
        .spacing(SP4),
        widget::number(text::body_medium(format!("{:.0}", s.volume)), dim::NUMBER),
    ]
    .spacing(SP12)
    .align_y(Alignment::Start);
    let seek = row![
        widget::number(text::small(fmt::clock(s.seek as u32)), dim::NUMBER),
        slider(0.0..=SEEK_LEN, s.seek, Msg::Seek).style(sl::seek),
        widget::number(
            text::small(fmt::remaining((SEEK_LEN - s.seek) as u32)),
            dim::NUMBER
        ),
    ]
    .spacing(SP12)
    .align_y(Alignment::Center);
    let balance = row![
        text::control("L").style(text::muted),
        widget::centred_slider(-1.0..=1.0, s.balance, 0.05, Msg::Balance, Msg::Noop),
        text::control("R").style(text::muted),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center);
    column![volume, seek, balance].spacing(SP16).into()
}

fn toggles(s: &State) -> Element<'_, Msg> {
    let cell = |caption: &'static str, t: Element<'static, Msg>| {
        column![t, text::caption(caption)].spacing(SP4)
    };
    row![
        cell(
            "On",
            widget::toggle(s.toggles[0], Some(|v| Msg::Toggle(0, v)))
        ),
        cell(
            "Off",
            widget::toggle(s.toggles[1], Some(|v| Msg::Toggle(1, v)))
        ),
        cell("Disabled on", widget::toggle(true, None::<fn(bool) -> Msg>)),
        cell(
            "Disabled off",
            widget::toggle(false, None::<fn(bool) -> Msg>)
        ),
    ]
    .spacing(SP24)
    .into()
}

fn list(s: &State) -> Element<'_, Msg> {
    let rows = ["Living room", "Kitchen", "Study"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            button(
                container(
                    row![
                        widget::room_dot(i == 0),
                        text::control(name),
                        space::horizontal(),
                        text::small(if i == 0 { "Playing" } else { "Standby" }),
                        crate::theme::icon::icon(
                            crate::theme::icon::Icon::ChevronRight,
                            crate::theme::icon::SMALL
                        )
                        .style(text::muted),
                    ]
                    .spacing(SP12)
                    .align_y(Alignment::Center),
                )
                .center_y(Length::Fill),
            )
            .width(Length::Fill)
            .height(HIT)
            .padding(Padding::from([0.0, SP12]))
            .style(btn::row(s.row == i))
            .on_press(Msg::Row(i))
            .into()
        });
    container(widget::separated(rows))
        .padding(SP8)
        .style(cont::panel)
        .into()
}

fn faders(s: &State) -> Element<'_, Msg> {
    let scale = column![
        text::caption("+12"),
        space::vertical(),
        text::caption("0"),
        space::vertical(),
        text::caption("−12"),
    ]
    .height(dim::FADER_HEIGHT)
    .align_x(Alignment::End);
    let mut r = row![column![Space::new().height(size::SMALL + SP8), scale,]].spacing(SP12);
    for (i, (v, f)) in s
        .faders
        .iter()
        .zip(["31", "62", "125", "250", "500"])
        .enumerate()
    {
        r = r.push(
            column![
                widget::number_centred(text::small_value(fmt::db(f64::from(*v))), dim::NUMBER),
                widget::fader(-12.0..=12.0, *v, move |x| Msg::Fader(i, x), None),
                text::caption(f),
            ]
            .spacing(SP8)
            .align_x(Alignment::Center),
        );
    }
    let dial = widget::volume_dial((s.dial * 100.0).round() as u8, |v| {
        Msg::Dial(f32::from(v) / 100.0)
    });
    row![r, space::horizontal(), dial]
        .align_y(Alignment::Center)
        .into()
}

fn keys(s: &State) -> Element<'_, Msg> {
    let mut presets = row![].spacing(SP8);
    for n in 1..=6 {
        presets = presets.push(widget::tip(
            widget::key(n.to_string(), Some(Msg::Noop)),
            "Preset name",
            Position::Top,
        ));
    }
    let mut chips = row![].spacing(SP8);
    for (i, name) in ["Flat", "Bass booster", "Vocal", "My curve"]
        .into_iter()
        .enumerate()
    {
        chips = chips.push(widget::chip(name, s.chip == i, Some(Msg::Chip(i))));
    }
    use crate::theme::icon::Icon;
    let transport = row![
        widget::icon_toggle(Icon::Shuffle, false, Some(Msg::Noop)),
        widget::icon_button(Icon::SkipBack, Some(Msg::Noop)),
        widget::play_button(false, Some(Msg::Noop)),
        widget::icon_button(Icon::SkipForward, Some(Msg::Noop)),
        widget::icon_toggle(Icon::Repeat, true, Some(Msg::Noop)),
        widget::play_button(true, None),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center);
    column![
        presets,
        chips,
        row![
            transport,
            space::horizontal(),
            widget::action("Factory reset", btn::danger, Some(Msg::Noop)),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(SP16)
    .into()
}

/// The text field, the small icon button, a note with its action and the one confirm row.
fn feedback<'a>() -> Element<'a, Msg> {
    use crate::theme::icon::Icon;
    column![
        row![
            container(widget::field("Save current as…", "").on_input(|_| Msg::Noop))
                .width(dim::SAVE_FIELD),
            widget::action_icon(Icon::Sleep, "30 min", btn::secondary, Some(Msg::Noop)),
            widget::tip(
                widget::small_icon_button(Icon::Close, Some(Msg::Noop)),
                "Remove",
                Position::Top
            ),
            widget::note("Loading presets…"),
        ]
        .spacing(SP12)
        .align_y(Alignment::Center),
        row![
            container(widget::note_with_action(
                "Can't reach this room.",
                "Retry",
                Msg::Noop
            ))
            .width(Length::Fill),
            widget::confirm("Clear preset 3?", "Clear", Msg::Noop, Msg::Noop),
        ]
        .spacing(SP12)
        .align_y(Alignment::Center),
    ]
    .spacing(SP8)
    .into()
}

type StyleFn = Box<dyn Fn(&iced::Theme, Status) -> iced::widget::button::Style>;

/// Every button style in Active, Hovered, Pressed and Disabled.
fn matrix<'a>() -> Element<'a, Msg> {
    let variants: Vec<(&str, StyleFn)> = vec![
        ("primary", Box::new(btn::primary)),
        ("secondary", Box::new(btn::secondary)),
        ("key", Box::new(btn::key)),
        ("chip", Box::new(btn::chip(false))),
        ("chip ✓", Box::new(btn::chip(true))),
        ("segment", Box::new(btn::segment(false))),
        ("segment ✓", Box::new(btn::segment(true))),
        ("icon", Box::new(btn::icon)),
        ("quiet", Box::new(btn::quiet)),
        ("row", Box::new(btn::row(false))),
        ("list row", Box::new(btn::list_row)),
        ("row open", Box::new(btn::list_row_open)),
        ("card", Box::new(btn::card)),
        ("tab", Box::new(btn::tab(false))),
        ("tab ✓", Box::new(btn::tab(true))),
        ("danger", Box::new(btn::danger)),
    ];
    let statuses = [
        ("Active", Status::Active),
        ("Hovered", Status::Hovered),
        ("Pressed", Status::Pressed),
        ("Disabled", Status::Disabled),
    ];
    let mut header = row![Space::new().width(STATE_W)].spacing(SP8);
    for (name, _) in &variants {
        header = header.push(container(text::caption(*name)).center_x(Length::Fill));
    }
    let mut rows = column![header].spacing(SP8);
    let variants = std::rc::Rc::new(variants);
    for (label, status) in statuses {
        let mut r = row![text::caption(label).width(STATE_W)]
            .spacing(SP8)
            .align_y(Alignment::Center);
        for i in 0..variants.len() {
            let v = variants.clone();
            r = r.push(
                button(container(text::control("Label")).center(Length::Fill))
                    .width(Length::Fill)
                    .height(HIT - SP8)
                    .style(move |t, _| (v[i].1)(t, status))
                    .on_press(Msg::Noop),
            );
        }
        rows = rows.push(r);
    }
    column![
        rows,
        rule::horizontal(BORDER).style(crate::theme::rule::line)
    ]
    .spacing(SP8)
    .into()
}
