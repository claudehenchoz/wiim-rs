//! Container styles: window ground, panels, segmented-control frame and the small filled
//! shapes (ticks, underline, centre line) the spec builds from containers.

use super::palette;
use super::tokens::{self, BORDER, FOCUS, RADIUS};
use iced::widget::container::Style;
use iced::{Border, Color, Theme};

fn filled(color: Color, radius: f32) -> Style {
    Style {
        background: Some(color.into()),
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..Style::default()
    }
}

/// Window background.
pub fn ground(theme: &Theme) -> Style {
    let p = palette(theme);
    Style {
        text_color: Some(p.ink),
        ..filled(p.ground, 0.0)
    }
}

/// `surface` panel with a 1 px `line` border, radius 10, no shadow.
pub fn panel(theme: &Theme) -> Style {
    let p = palette(theme);
    Style {
        text_color: Some(p.ink),
        background: Some(p.surface.into()),
        border: Border {
            color: p.line,
            width: BORDER,
            radius: RADIUS.panel.into(),
        },
        ..Style::default()
    }
}

/// Frame around a segmented control: `control` border, radius 6.
pub fn segmented(theme: &Theme) -> Style {
    let p = palette(theme);
    Style {
        border: Border {
            color: p.control,
            width: BORDER,
            radius: RADIUS.control.into(),
        },
        ..Style::default()
    }
}

/// A selected list row (`raised`).
pub fn row_selected(theme: &Theme) -> Style {
    filled(palette(theme).raised, RADIUS.control)
}

/// One tick of the volume scale.
pub fn tick(theme: &Theme) -> Style {
    filled(palette(theme).control, 0.0)
}

/// 2 px underline under the active tab.
pub fn underline(theme: &Theme) -> Style {
    filled(palette(theme).ink, 0.0)
}

/// 0 dB line behind an EQ fader.
pub fn centre_line(theme: &Theme) -> Style {
    filled(palette(theme).line, 0.0)
}

/// Vertical divider between groups of controls.
pub fn divider(theme: &Theme) -> Style {
    filled(palette(theme).line, 0.0)
}

/// Small "on" dot under shuffle/repeat, and the "playing" dot in room lists.
pub fn dot_on(theme: &Theme) -> Style {
    filled(palette(theme).accent, tokens::dim::DOT)
}

/// 2 px `ink` focus outline drawn 2 px outside a control (wrap the control in this
/// container with 2 + 2 px padding). Never the accent.
pub fn focus_ring(theme: &Theme) -> Style {
    Style {
        border: Border {
            color: palette(theme).ink,
            width: FOCUS,
            radius: (RADIUS.control + FOCUS + FOCUS).into(),
        },
        ..Style::default()
    }
}

/// Code sample: always the dark surface, also in the light theme (as in the reference).
pub fn code(_theme: &Theme) -> Style {
    let p = &tokens::DARK;
    Style {
        text_color: Some(p.ink),
        ..filled(p.surface, RADIUS.panel)
    }
}

// ---- gallery only: show token values ------------------------------------------------

/// A colour swatch with a `control` border.
pub fn swatch(color: Color) -> impl Fn(&Theme) -> Style {
    move |theme| Style {
        background: Some(color.into()),
        border: Border {
            color: palette(theme).control,
            width: BORDER,
            radius: RADIUS.control.into(),
        },
        ..Style::default()
    }
}

/// A solid `ink` bar (spacing scale).
pub fn bar(theme: &Theme) -> Style {
    filled(palette(theme).ink, 0.0)
}

/// A 1.5 px `ink` outline with the given radius (radius scale).
pub fn outline(radius: f32) -> impl Fn(&Theme) -> Style {
    move |theme| Style {
        border: Border {
            color: palette(theme).ink,
            width: tokens::dim::VOLUME_HANDLE_BORDER,
            radius: radius.into(),
        },
        ..Style::default()
    }
}
