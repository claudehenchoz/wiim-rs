//! Button styles. Every function handles all four states:
//! Active, Hovered (`raised` background), Pressed (`line` background, darker border) and
//! Disabled (`disabled_text`, faint border). Focus is drawn by
//! [`super::container::focus_ring`] around the button.

use super::tokens::{BORDER, Palette, RADIUS, dim};
use super::{mix, palette};
use iced::widget::button::{Status, Style};
use iced::{Background, Border, Color, Theme};

fn style(bg: Option<Color>, text: Color, border: Color, width: f32, radius: f32) -> Style {
    Style {
        background: bg.map(Background::Color),
        text_color: text,
        border: Border {
            color: border,
            width,
            radius: radius.into(),
        },
        ..Style::default()
    }
}

/// The shared state ladder for outlined controls.
fn outlined(p: &Palette, status: Status, rest_bg: Option<Color>, text: Color) -> Style {
    let r = RADIUS.control;
    match status {
        Status::Active => style(rest_bg, text, p.control, BORDER, r),
        Status::Hovered => style(Some(p.raised), text, p.control, BORDER, r),
        Status::Pressed => style(Some(p.line), text, p.pressed_border, BORDER, r),
        Status::Disabled => style(None, p.disabled_text, p.disabled_border, BORDER, r),
    }
}

/// The ladder for borderless controls (icons, tabs, rows).
fn plain(p: &Palette, status: Status, text: Color) -> Style {
    let r = RADIUS.control;
    let none = Color::TRANSPARENT;
    match status {
        Status::Active => style(None, text, none, 0.0, r),
        Status::Hovered => style(Some(p.raised), text, none, 0.0, r),
        Status::Pressed => style(Some(p.line), text, none, 0.0, r),
        Status::Disabled => style(None, p.disabled_text, none, 0.0, r),
    }
}

/// Standard action ("Reboot", "Ungroup", "Add"): `control` outline, no fill.
pub fn secondary(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    outlined(p, status, None, p.ink)
}

/// Preset key and other `surface` keys.
pub fn key(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    outlined(p, status, Some(p.surface), p.ink)
}

/// The "yes" of a destructive confirmation (factory reset, delete, clear, forget):
/// `danger` text and border.
pub fn danger(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let r = RADIUS.control;
    match status {
        Status::Active => style(None, p.danger, p.danger, BORDER, r),
        Status::Hovered => style(Some(p.raised), p.danger, p.danger, BORDER, r),
        Status::Pressed => style(Some(p.line), p.danger, p.danger, BORDER, r),
        Status::Disabled => style(None, p.disabled_text, p.disabled_border, BORDER, r),
    }
}

/// Icon button (mute, prev/next, chevrons): `ink`, no outline.
pub fn icon(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    plain(p, status, p.ink)
}

/// A toggling icon (shuffle, repeat): `ink` when on, `muted` when off. The "on" dot is
/// drawn separately ([`super::widget::icon_toggle`]).
pub fn icon_toggle(on: bool) -> impl Fn(&Theme, Status) -> Style {
    move |theme, status| {
        let p = palette(theme);
        plain(p, status, if on { p.ink } else { p.muted })
    }
}

/// A quiet text action in `ink_2` ("Add device by IP", "Group rooms").
pub fn quiet(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    plain(p, status, p.ink_2)
}

/// One segment of a segmented control. The selected segment is filled with `ink` and its
/// text is `surface`.
pub fn segment(selected: bool) -> impl Fn(&Theme, Status) -> Style {
    move |theme, status| {
        let p = palette(theme);
        let r = RADIUS.control - BORDER;
        let none = Color::TRANSPARENT;
        match (selected, status) {
            (_, Status::Disabled) => style(None, p.disabled_text, none, 0.0, r),
            (true, Status::Pressed) => style(Some(p.ink_2), p.surface, none, 0.0, r),
            (true, Status::Hovered) => style(Some(selected_hover(p)), p.surface, none, 0.0, r),
            (true, _) => style(Some(p.ink), p.surface, none, 0.0, r),
            (false, Status::Active) => style(None, p.ink, none, 0.0, r),
            (false, Status::Hovered) => style(Some(p.raised), p.ink, none, 0.0, r),
            (false, Status::Pressed) => style(Some(p.line), p.ink, none, 0.0, r),
        }
    }
}

/// A selected segment or chip under the pointer: `ink` eased halfway to `ink_2`.
fn selected_hover(p: &Palette) -> Color {
    mix(p.ink, p.ink_2, 0.5)
}

/// A tab label. The active tab is `ink`; others are `muted` until hovered and `ink_2` while
/// pressed. Tabs have no fill, as in the reference. The underline is a separate container
/// ([`super::widget::tabs`]), because iced borders cover all four sides.
pub fn tab(active: bool) -> impl Fn(&Theme, Status) -> Style {
    move |theme, status| {
        let p = palette(theme);
        let none = Color::TRANSPARENT;
        let text = match status {
            Status::Disabled => p.disabled_text,
            _ if active => p.ink,
            Status::Hovered => p.ink,
            Status::Pressed => p.ink_2,
            Status::Active => p.muted,
        };
        style(None, text, none, 0.0, 0.0)
    }
}

/// A list row (rooms, settings). Selected rows are `raised`.
pub fn row(selected: bool) -> impl Fn(&Theme, Status) -> Style {
    move |theme, status| {
        let p = palette(theme);
        match status {
            Status::Active | Status::Hovered if selected => plain(p, Status::Hovered, p.ink),
            _ => plain(p, status, p.ink),
        }
    }
}

/// A preset chip (EQ presets). Selected like a segment, otherwise outlined.
/// Chips are pills: a full radius on the 44 px control.
const PILL: f32 = super::tokens::HIT / 2.0;

pub fn chip(selected: bool) -> impl Fn(&Theme, Status) -> Style {
    move |theme, status| {
        let p = palette(theme);
        if selected && status != Status::Disabled {
            let bg = match status {
                Status::Pressed => p.ink_2,
                Status::Hovered => selected_hover(p),
                _ => p.ink,
            };
            style(Some(bg), p.surface, bg, BORDER, PILL)
        } else {
            Style {
                border: Border {
                    radius: PILL.into(),
                    ..outlined(p, status, None, p.ink).border
                },
                ..outlined(p, status, None, p.ink)
            }
        }
    }
}

/// The play/pause button: a 64 px `accent` circle. Hover and press darken the accent a
/// little; disabled (nothing playing) turns it to `control`.
pub fn play(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let r = dim::PLAY / 2.0;
    let none = Color::TRANSPARENT;
    match status {
        Status::Active => style(Some(p.accent), p.knob, none, 0.0, r),
        Status::Hovered => style(Some(mix(p.accent, p.ink, 0.12)), p.knob, none, 0.0, r),
        Status::Pressed => style(Some(mix(p.accent, p.ink, 0.24)), p.knob, none, 0.0, r),
        Status::Disabled => style(Some(p.control), p.disabled_text, none, 0.0, r),
    }
}

/// A full-width row inside a panel (settings): no fill at rest, `raised` on hover, square
/// corners so the highlight meets the panel's separators.
pub fn list_row(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    Style {
        border: Border::default(),
        ..plain(p, status, p.ink)
    }
}

/// A settings row whose editor is open underneath: `raised`, like a selected room.
pub fn list_row_open(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    match status {
        Status::Active | Status::Hovered => list_row(theme, Status::Hovered),
        _ => Style {
            border: Border::default(),
            ..plain(p, status, p.ink)
        },
    }
}

/// The one filled action on a page (Save in the alarm form): `ink` with `surface` text. Not
/// the accent, which is only for playing, on and live.
pub fn primary(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let r = RADIUS.control;
    let none = Color::TRANSPARENT;
    match status {
        Status::Active => style(Some(p.ink), p.surface, none, 0.0, r),
        Status::Hovered => style(Some(p.ink_2), p.surface, none, 0.0, r),
        Status::Pressed => style(Some(selected_hover(p)), p.surface, none, 0.0, r),
        Status::Disabled => style(None, p.disabled_text, p.disabled_border, BORDER, r),
    }
}

/// A pressable card (saved group): a `surface` panel that turns `raised` on hover.
pub fn card(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let r = RADIUS.panel;
    match status {
        Status::Active => style(Some(p.surface), p.ink, p.line, BORDER, r),
        Status::Hovered => style(Some(p.raised), p.ink, p.line, BORDER, r),
        Status::Pressed => style(Some(p.line), p.ink, p.pressed_border, BORDER, r),
        Status::Disabled => style(None, p.disabled_text, p.disabled_border, BORDER, r),
    }
}
