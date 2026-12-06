//! Toggle: `accent` when on, `control` when off, with a white knob.

use super::palette;
use super::tokens::{BORDER, dim};
use iced::widget::toggler::{Status, Style};
use iced::{Color, Theme};

pub fn toggle(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let (track, knob, border) = match status {
        Status::Active { is_toggled: true } => (p.accent, p.knob, Color::TRANSPARENT),
        Status::Active { is_toggled: false } => (p.control, p.knob, Color::TRANSPARENT),
        // Hover outlines the track in `muted`; the accent itself never changes.
        Status::Hovered { is_toggled: true } => (p.accent, p.knob, p.muted),
        Status::Hovered { is_toggled: false } => (p.control, p.knob, p.muted),
        Status::Disabled { is_toggled: true } => (p.line, p.surface, Color::TRANSPARENT),
        Status::Disabled { is_toggled: false } => {
            (p.disabled_border, p.surface, Color::TRANSPARENT)
        }
    };
    Style {
        background: track.into(),
        background_border_width: if border == Color::TRANSPARENT {
            0.0
        } else {
            BORDER
        },
        background_border_color: border,
        foreground: knob.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(p.ink),
        border_radius: Some((dim::TOGGLE / 2.0).into()),
        padding_ratio: 0.1,
    }
}
