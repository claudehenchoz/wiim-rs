//! Composite widgets from the spec's mapping table, built from iced widgets and the style
//! functions in this module. Views use these instead of re-assembling the parts.

use super::tokens::{BORDER, FOCUS, HIT, SP4, SP12, SP16, SP28, dim};
use super::{button as btn, container as cont, rule as rl, slider as sl, text, toggler as tg};
use iced::widget::{
    Space, button, column, container, row, rule, space, stack, toggler, vertical_slider,
};
use iced::{Alignment, Element, Length, Padding};

/// A standard text button (44 px tall, 16 px side padding) with the given style.
pub fn action<'a, M: Clone + 'a>(
    label: &'a str,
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
            text::control(label.to_string()).font(super::INTER_MEDIUM)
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
    let mut s = vertical_slider(range, value, on_change)
        .width(dim::FADER_HANDLE_W)
        .height(dim::FADER_HEIGHT)
        .step(0.1)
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
    let s = iced::widget::slider(range, value, on_change)
        .step(step)
        .on_release(on_release)
        .style(sl::centred);
    container(stack![mark, s])
        .height(dim::VOLUME_HANDLE)
        .width(Length::Fill)
        .into()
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
    use iced::widget::pick_list::{Handle, Icon};
    use iced::widget::text::{LineHeight, Shaping};
    iced::widget::pick_list(options, selected, on_select)
        .text_size(super::tokens::size::CONTROL)
        .padding(SP12)
        .style(super::pick_list::field)
        .menu_style(super::pick_list::menu)
        .handle(Handle::Static(Icon {
            font: super::icon::LUCIDE,
            code_point: super::icon::Icon::ChevronDown.codepoint(),
            size: Some(super::tokens::size::CONTROL.into()),
            line_height: LineHeight::Relative(1.0),
            shaping: Shaping::Basic,
        }))
        .into()
}

/// A toggle (on = `accent`). Disabled when `on_toggle` is `None`.
pub fn toggle<'a, M: 'a>(
    is_on: bool,
    on_toggle: Option<impl Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    let t = toggler(is_on).size(dim::TOGGLE).style(tg::toggle);
    let t = match on_toggle {
        Some(f) => t.on_toggle(f),
        None => t,
    };
    // Keep the clickable area at least 44 px tall.
    container(t).center_y(HIT).into()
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
