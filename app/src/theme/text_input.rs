//! Text field: `surface` with a `control` outline (radius 6); a 2 px `ink` outline when
//! focused.

use super::palette;
use super::tokens::{BORDER, FOCUS, RADIUS};
use iced::widget::text_input::{Status, Style};
use iced::{Border, Theme};

pub fn field(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let border = match status {
        Status::Active => p.control,
        Status::Hovered => p.pressed_border,
        Status::Focused { .. } => p.ink,
        Status::Disabled => p.disabled_border,
    };
    Style {
        background: p.surface.into(),
        border: Border {
            color: border,
            width: if matches!(status, Status::Focused { .. }) {
                FOCUS
            } else {
                BORDER
            },
            radius: RADIUS.control.into(),
        },
        icon: p.muted,
        placeholder: p.muted,
        value: if status == Status::Disabled {
            p.disabled_text
        } else {
            p.ink
        },
        selection: p.raised,
    }
}
