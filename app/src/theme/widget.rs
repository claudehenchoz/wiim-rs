//! Composite widgets from the spec's mapping table, built from iced widgets and the style
//! functions in this module. Views use these instead of re-assembling the parts.

use super::tokens::{BORDER, FOCUS, HIT, SP4, SP8, SP12, SP16, SP28, dim, size};
use super::{button as btn, container as cont, rule as rl, slider as sl, text, toggler as tg};
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, mouse_area, row, rule, space, stack, text_input, toggler,
    tooltip, vertical_slider,
};
use iced::{Alignment, Element, Length, Padding};
use std::time::Duration;

/// Padding that makes a one-line field (text input, picker) exactly `HIT` tall: iced sizes
/// them from the text's line height (1.3 × size) plus this.
const FIELD_PAD: Padding = Padding {
    top: (HIT - size::CONTROL * 1.3) / 2.0,
    bottom: (HIT - size::CONTROL * 1.3) / 2.0,
    left: SP12,
    right: SP12,
};

/// A text field in the outlined-control style, 44 px tall.
pub fn field<'a, M: Clone + 'a>(placeholder: &str, value: &str) -> text_input::TextInput<'a, M> {
    text_input(placeholder, value)
        .size(size::CONTROL)
        .padding(FIELD_PAD)
        .style(super::text_input::field)
}

/// A standard text button with an icon before its label ("+ Join Kitchen", the sleep timer).
pub fn action_icon<'a, M: Clone + 'a>(
    i: super::icon::Icon,
    label: impl iced::widget::text::IntoFragment<'a>,
    style: impl Fn(&iced::Theme, button::Status) -> button::Style + 'a,
    on_press: Option<M>,
) -> button::Button<'a, M> {
    button(
        container(
            row![
                super::icon::icon(i, super::icon::SMALL),
                text::control(label)
            ]
            .spacing(SP8)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .height(HIT)
    .padding(Padding::from([0.0, SP16]))
    .style(style)
    .on_press_maybe(on_press)
}

/// A chip: one of a set of choices (EQ presets, standby times, alarm days). The selected
/// chip is filled with `ink`.
pub fn chip<'a, M: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    selected: bool,
    on_press: Option<M>,
) -> button::Button<'a, M> {
    let label = if selected {
        text::control_medium(label)
    } else {
        text::control(label)
    };
    button(container(label).center_y(Length::Fill))
        .height(HIT)
        .padding(Padding::from([0.0, SP16]))
        .style(btn::chip(selected))
        .on_press_maybe(on_press)
}

/// A 44 × 44 `surface` key with a short label (preset keys).
pub fn key<'a, M: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: Option<M>,
) -> button::Button<'a, M> {
    button(container(text::control_medium(label)).center(Length::Fill))
        .width(HIT)
        .height(HIT)
        .padding(0)
        .style(btn::key)
        .on_press_maybe(on_press)
}

/// The inline confirmation of a destructive action: the question, the action in `danger`,
/// and Cancel. Esc cancels too.
pub fn confirm<'a, M: Clone + 'a>(
    question: impl iced::widget::text::IntoFragment<'a>,
    action: &'a str,
    yes: M,
    no: M,
) -> Element<'a, M> {
    row![
        text::control(question).style(text::muted),
        self::action(action, btn::danger, Some(yes)),
        self::action("Cancel", btn::quiet, Some(no)),
    ]
    .spacing(SP8)
    .align_y(Alignment::Center)
    .into()
}

/// A calm line for loading and empty states ("Loading presets…", "This folder is empty.").
pub fn note<'a, M: 'a>(s: impl iced::widget::text::IntoFragment<'a>) -> Element<'a, M> {
    container(text::body(s).style(text::muted))
        .padding(Padding::from([SP12, 0.0]))
        .into()
}

/// A note with one way out ("Couldn't read the presets." [Retry]).
pub fn note_with_action<'a, M: Clone + 'a>(
    s: impl iced::widget::text::IntoFragment<'a>,
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: M,
) -> Element<'a, M> {
    row![
        text::body(s).style(text::muted),
        action(label, btn::secondary, Some(on_press)),
    ]
    .spacing(SP16)
    .align_y(Alignment::Center)
    .wrap()
    .into()
}

/// A `surface` panel with the standard padding.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding(dim::PANEL_PAD)
        .width(Length::Fill)
        .style(cont::panel)
        .into()
}

/// One line of text that is cut off at the edge instead of wrapping (iced has no ellipsis).
pub fn one_line<'a, M: 'a>(t: iced::widget::Text<'a>) -> Element<'a, M> {
    container(t.wrapping(Wrapping::None))
        .width(Length::Fill)
        .clip(true)
        .into()
}

/// Names an icon-only control when the pointer rests on it.
pub fn tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    label: impl iced::widget::text::IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, M> {
    tooltip(
        content,
        container(text::control(label))
            .padding(Padding::from([SP4, SP8]))
            .style(cont::popover),
        position,
    )
    .gap(SP4)
    .delay(Duration::from_millis(dim::TIP_DELAY_MS))
    .into()
}

/// A slider with its live value in a fixed-width box on the right.
pub fn with_value<'a, M: 'a>(
    slider: impl Into<Element<'a, M>>,
    value: impl iced::widget::text::IntoFragment<'a>,
) -> iced::widget::Row<'a, M> {
    row![slider.into(), number(text::value(value), dim::NUMBER)]
        .spacing(SP12)
        .align_y(Alignment::Center)
}

/// A 44 × 44 button with an 18 px icon, for actions inside rows (move, remove, forget).
pub fn small_icon_button<'a, M: Clone + 'a>(
    i: super::icon::Icon,
    on_press: Option<M>,
) -> Element<'a, M> {
    button(container(super::icon::icon(i, super::icon::SMALL)).center(Length::Fill))
        .width(HIT)
        .height(HIT)
        .padding(0)
        .style(btn::icon)
        .on_press_maybe(on_press)
        .into()
}

/// One choice in [`choice`]'s drop-down.
#[derive(Debug, Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// The width a segmented control with these labels needs, near enough: iced can't measure
/// text in a view, so this takes an average glyph as 0.56 of the type size.
fn segmented_width(labels: &[&str]) -> f32 {
    let glyph = size::CONTROL * 0.56;
    labels
        .iter()
        .map(|l| l.chars().count() as f32 * glyph + 2.0 * SP16 + BORDER)
        .sum::<f32>()
        + BORDER
}

/// One of several: a segmented control when it fits in `available`, a drop-down when not
/// (a room with many inputs in a narrow window).
pub fn choice<'a, T, M>(
    options: &[(T, &str)],
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
    available: f32,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
    if segmented_width(&labels) <= available {
        return segmented(options, selected, on_select);
    }
    let all: Vec<Choice<T>> = options
        .iter()
        .map(|&(value, label)| Choice {
            value,
            label: label.to_string(),
        })
        .collect();
    let current = all.iter().find(|c| Some(c.value) == selected).cloned();
    picker(all, current, move |c: Choice<T>| on_select(c.value))
}

/// A standard text button (44 px tall, 16 px side padding) with the given style.
pub fn action<'a, M: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    style: impl Fn(&iced::Theme, button::Status) -> button::Style + 'a,
    on_press: Option<M>,
) -> button::Button<'a, M> {
    button(container(text::control(label)).center_y(Length::Fill))
        .height(HIT)
        .padding(Padding::from([0.0, SP16]))
        .style(style)
        .on_press_maybe(on_press)
}

/// Wraps a control in the 2 px `ink` focus outline, offset by 2 px.
pub fn focus<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding(FOCUS + FOCUS)
        .style(cont::focus_ring)
        .into()
}

/// A changing number in a fixed-width, right-aligned box so it never jitters.
pub fn number<'a, M: 'a>(content: impl Into<Element<'a, M>>, width: f32) -> Element<'a, M> {
    container(content).align_right(width).into()
}

/// The volume dial with the value and "VOLUME" in its knob. `volume` is 0–100.
pub fn volume_dial<'a, M: 'a>(volume: u8, on_change: impl Fn(u8) -> M + 'a) -> Element<'a, M> {
    let readout = container(
        column![
            number_centred(text::dial_value(volume.to_string()), dim::DIAL / 2.0),
            text::label("Volume"),
        ]
        .spacing(SP4)
        .align_x(Alignment::Center),
    )
    .center(dim::DIAL);
    stack![
        super::dial::dial(f32::from(volume) / 100.0, move |t| on_change(
            (t * 100.0).round() as u8
        )),
        readout,
    ]
    .into()
}

/// A changing number in a fixed-width, centred box.
pub fn number_centred<'a, M: 'a>(content: impl Into<Element<'a, M>>, width: f32) -> Element<'a, M> {
    container(content).center_x(width).into()
}

/// A changing number in a fixed-width, left-aligned box.
pub fn number_start<'a, M: 'a>(content: impl Into<Element<'a, M>>, width: f32) -> Element<'a, M> {
    container(content).align_left(width).into()
}

/// A room's status dot: filled `accent` when playing, a hollow `muted` ring otherwise.
pub fn room_dot<'a, M: 'a>(playing: bool) -> Element<'a, M> {
    container(Space::new())
        .width(dim::ROOM_DOT)
        .height(dim::ROOM_DOT)
        .style(if playing {
            cont::room_playing
        } else {
            cont::room_idle
        })
        .into()
}

/// A 44 × 44 toggling icon (shuffle, repeat): `ink` with an `accent` dot 4 px from the
/// bottom when on, `muted` when off.
pub fn icon_toggle<'a, M: Clone + 'a>(
    i: super::icon::Icon,
    on: bool,
    on_press: Option<M>,
) -> Element<'a, M> {
    let glyph = container(super::icon::icon(i, super::icon::REGULAR)).center(Length::Fill);
    let dot = container(on_dot(on))
        .center_x(Length::Fill)
        .align_bottom(Length::Fill)
        .padding(Padding {
            bottom: SP4,
            ..Padding::ZERO
        });
    button(stack![glyph, dot])
        .width(HIT)
        .height(HIT)
        .padding(0)
        .style(btn::icon_toggle(on))
        .on_press_maybe(on_press)
        .into()
}

/// The 11 ticks under the volume slider, spread evenly across the available width.
pub fn ticks<'a, M: 'a>() -> Element<'a, M> {
    let mut r = row![].width(Length::Fill).height(dim::TICK_HEIGHT);
    for i in 0..dim::TICKS {
        if i > 0 {
            r = r.push(space::horizontal());
        }
        r = r.push(
            container(Space::new())
                .width(BORDER)
                .height(dim::TICK_HEIGHT)
                .style(cont::tick),
        );
    }
    // Inset by the handle radius so the first and last tick sit under the rail ends.
    container(r)
        .padding(Padding::from([0.0, dim::VOLUME_HANDLE / 2.0]))
        .into()
}

/// A segmented control: a row of buttons inside a `control` frame (radius 6). The selected
/// segment is filled with `ink`.
pub fn segmented<'a, T, M>(
    options: &[(T, &str)],
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let mut r = row![].spacing(0).height(Length::Fill);
    for (i, &(value, label)) in options.iter().enumerate() {
        let on = selected == Some(value);
        if i > 0 {
            r = r.push(
                container(Space::new())
                    .width(BORDER)
                    .height(Length::Fill)
                    .style(cont::segment_divider),
            );
        }
        let label = if on {
            text::control_medium(label.to_string())
        } else {
            text::control(label.to_string())
        };
        r = r.push(
            button(container(label).center_y(Length::Fill))
                .height(Length::Fill)
                .padding(Padding::from([0.0, SP16]))
                .style(btn::segment(on))
                .on_press(on_select(value)),
        );
    }
    container(r)
        .height(HIT)
        .padding(BORDER)
        .style(cont::segmented)
        .into()
}

/// A tab bar: buttons in a row, a 2 px `ink` underline under the active tab, and a
/// full-width 1 px `line` rule underneath.
pub fn tabs<'a, T, M>(
    items: &[(T, &str)],
    active: T,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let mut r = row![].spacing(SP28).align_y(Alignment::End);
    for &(value, label) in items {
        let on = value == active;
        let underline: Element<'a, M> = if on {
            container(Space::new())
                .width(Length::Fill)
                .height(FOCUS)
                .style(cont::underline)
                .into()
        } else {
            Space::new().height(FOCUS).into()
        };
        r = r.push(
            column![
                button(
                    // Text sits 12 px above the underline, as in the reference.
                    container(if on {
                        text::body_medium(label.to_string())
                    } else {
                        text::body(label.to_string())
                    })
                    .height(HIT - FOCUS)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding(Padding {
                        bottom: SP12,
                        ..Padding::ZERO
                    })
                )
                .padding(0)
                .style(btn::tab(on))
                .on_press(on_select(value)),
                underline,
            ]
            .width(Length::Shrink),
        );
    }
    column![r, rule::horizontal(BORDER).style(rl::line)].into()
}

/// Rows separated by 1 px `line` rules (never bordered rows).
pub fn separated<'a, M: 'a>(rows: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    let mut c = column![];
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.push(rule::horizontal(BORDER).style(rl::line));
        }
        c = c.push(r);
    }
    c.into()
}

/// An EQ fader: a 200 px `vertical_slider` with a 28×12 handle and the 0 dB centre line
/// drawn behind it. `range` must be symmetric around 0.
pub fn fader<'a, M: Clone + 'a>(
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    on_change: impl Fn(f32) -> M + 'a,
    on_release: Option<M>,
) -> Element<'a, M> {
    let centre = container(
        container(Space::new())
            .width(dim::FADER_HANDLE_W)
            .height(BORDER)
            .style(cont::centre_line),
    )
    .center_y(dim::FADER_HEIGHT);
    // Ctrl+click puts the fader back at 0 dB.
    let mut s = vertical_slider(range, value, on_change)
        .width(dim::FADER_HANDLE_W)
        .height(dim::FADER_HEIGHT)
        .step(0.5)
        .default(0.0_f32)
        .style(sl::fader);
    if let Some(m) = on_release {
        s = s.on_release(m);
    }
    stack![centre, s].into()
}

/// A horizontal slider whose zero is in the middle (balance), with a centre mark behind it.
pub fn centred_slider<'a, M: Clone + 'a>(
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> M + 'a,
    on_release: M,
) -> Element<'a, M> {
    let mark = container(
        container(Space::new())
            .width(BORDER)
            .height(dim::CENTRE_TICK)
            .style(cont::centre_tick),
    )
    .center(Length::Fill);
    // Ctrl+click puts it back in the centre.
    let s = iced::widget::slider(range, value, on_change)
        .step(step)
        .default(0.0_f32)
        .on_release(on_release)
        .style(sl::centred);
    container(stack![mark, s])
        .height(dim::VOLUME_HANDLE)
        .width(Length::Fill)
        .into()
}

fn pick<'a, T, M>(
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> iced::widget::PickList<'a, T, Vec<T>, T, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    use iced::widget::pick_list::{Handle, Icon};
    use iced::widget::text::{LineHeight, Shaping};
    iced::widget::pick_list(options, selected, on_select)
        .text_size(size::CONTROL)
        .padding(FIELD_PAD)
        .style(super::pick_list::field)
        .menu_style(super::pick_list::menu)
        .handle(Handle::Static(Icon {
            font: super::icon::LUCIDE,
            code_point: super::icon::Icon::ChevronDown.codepoint(),
            size: Some(size::CONTROL.into()),
            line_height: LineHeight::Relative(1.0),
            shaping: Shaping::Basic,
        }))
}

/// A drop-down in the outlined-control style, with a chevron handle.
pub fn picker<'a, T, M>(
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    pick(options, selected, on_select).into()
}

/// A drop-down that acts instead of holding a value: it shows `label` ("Join…") and
/// choosing an option does it.
pub fn menu<'a, T, M>(
    label: &str,
    options: Vec<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    pick(options, None, on_select).placeholder(label).into()
}

/// A toggle (on = `accent`). Disabled when `on_toggle` is `None`.
pub fn toggle<'a, M: Clone + 'a>(
    is_on: bool,
    on_toggle: Option<impl Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    let t = toggler(is_on).size(dim::TOGGLE).style(tg::toggle);
    match on_toggle {
        Some(f) => {
            // The switch is 40 × 20; the 44 px box around it is clickable too.
            let flip = f(!is_on);
            mouse_area(container(t.on_toggle(f)).center(HIT))
                .on_press(flip)
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        }
        None => container(t).center(HIT).into(),
    }
}

/// A 44 × 44 icon button (`ink_2`, `raised` on hover).
pub fn icon_button<'a, M: Clone + 'a>(i: super::icon::Icon, on_press: Option<M>) -> Element<'a, M> {
    button(container(super::icon::icon(i, super::icon::REGULAR)).center(Length::Fill))
        .width(HIT)
        .height(HIT)
        .padding(0)
        .style(btn::icon)
        .on_press_maybe(on_press)
        .into()
}

/// The 64 px accent play/pause button. Disabled (nothing playing) when `on_press` is `None`.
pub fn play_button<'a, M: Clone + 'a>(playing: bool, on_press: Option<M>) -> Element<'a, M> {
    play_button_sized(playing, dim::PLAY, on_press)
}

/// The play/pause button at another diameter (56 px in the compact remote).
pub fn play_button_sized<'a, M: Clone + 'a>(
    playing: bool,
    size: f32,
    on_press: Option<M>,
) -> Element<'a, M> {
    use super::icon::{Icon, LARGE, icon};
    let glyph = if playing { Icon::Pause } else { Icon::Play };
    button(container(icon(glyph, LARGE)).center(Length::Fill))
        .width(size)
        .height(size)
        .padding(0)
        .style(btn::play)
        .on_press_maybe(on_press)
        .into()
}

/// The small accent dot under shuffle/repeat when it is on (an empty box of the same size
/// when off, so the layout doesn't move).
pub fn on_dot<'a, M: 'a>(on: bool) -> Element<'a, M> {
    let c = container(Space::new()).width(dim::DOT).height(dim::DOT);
    if on {
        c.style(cont::dot_on).into()
    } else {
        c.into()
    }
}
