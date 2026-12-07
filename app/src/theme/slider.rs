//! Slider styles: volume and seek (horizontal) and the EQ fader (`vertical_slider`).
//! Rails are 2 px: `ink` up to the value, `control` after it.

use super::palette;
use super::tokens::{Palette, RADIUS, dim};
use iced::widget::slider::{Handle, HandleShape, Rail, Status, Style};
use iced::{Border, Color, Theme};

fn rail(p: &Palette) -> Rail {
    Rail {
        backgrounds: (p.ink.into(), p.control.into()),
        width: dim::RAIL,
        border: Border {
            radius: (dim::RAIL / 2.0).into(),
            ..Border::default()
        },
    }
}

/// Volume: 16 px circular handle, `surface` fill, 1.5 px `ink` border.
pub fn volume(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let fill = match status {
        Status::Active => p.surface,
        Status::Hovered => p.raised,
        Status::Dragged => p.line,
    };
    Style {
        rail: rail(p),
        handle: Handle {
            shape: HandleShape::Circle {
                radius: dim::VOLUME_HANDLE / 2.0,
            },
            background: fill.into(),
            border_width: dim::VOLUME_HANDLE_BORDER,
            border_color: p.ink,
        },
    }
}

/// Seek: 12 px solid `ink` handle that grows slightly under the pointer.
pub fn seek(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let d = match status {
        Status::Active => dim::SEEK_HANDLE,
        Status::Hovered | Status::Dragged => dim::SEEK_HANDLE + 2.0,
    };
    Style {
        rail: rail(p),
        handle: Handle {
            shape: HandleShape::Circle { radius: d / 2.0 },
            background: p.ink.into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

/// A slider whose zero is in the middle (balance): a plain `control` rail and a 12 px
/// `ink` handle. The centre mark is drawn behind it by [`super::widget::centred_slider`].
pub fn centred(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let s = seek(theme, status);
    Style {
        rail: Rail {
            backgrounds: (p.control.into(), p.control.into()),
            ..s.rail
        },
        ..s
    }
}

/// EQ fader for `vertical_slider` (set `.width(dim::FADER_HANDLE_W)` and
/// `.height(dim::FADER_HEIGHT)`): a 28×12 rectangular `ink` handle at radius 3 on a plain
/// `control` rail. The 0 dB line is drawn behind it by [`super::widget::fader`].
pub fn fader(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let handle = match status {
        Status::Active => p.ink,
        Status::Hovered | Status::Dragged => p.ink_2,
    };
    Style {
        rail: Rail {
            backgrounds: (p.line.into(), p.line.into()),
            ..rail(p)
        },
        handle: Handle {
            shape: HandleShape::Rectangle {
                width: dim::FADER_HANDLE_H,
                border_radius: RADIUS.fader.into(),
            },
            background: handle.into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}
