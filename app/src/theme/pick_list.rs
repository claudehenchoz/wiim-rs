//! Drop-down picker ("Applies to [Wi-Fi]", PEQ filter type): a `control` outline at radius 6
//! like the other outlined controls, and a `surface` menu with a `line` border.

use super::palette;
use super::tokens::{BORDER, RADIUS};
use iced::overlay::menu;
use iced::widget::pick_list::{Status, Style};
use iced::{Border, Theme};

pub fn field(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let (bg, border) = match status {
        Status::Active => (None, p.control),
        Status::Hovered => (Some(p.raised), p.control),
        Status::Opened { .. } => (Some(p.raised), p.ink),
    };
    Style {
        text_color: p.ink,
        placeholder_color: p.muted,
        handle_color: p.ink_2,
        background: bg.unwrap_or(iced::Color::TRANSPARENT).into(),
        border: Border {
            color: border,
            width: BORDER,
            radius: RADIUS.control.into(),
        },
    }
}

/// A borderless picker that reads as a title (the compact remote's room picker):
/// `raised` behind it on hover and while open.
pub fn bare(theme: &Theme, status: Status) -> Style {
    let p = palette(theme);
    let bg = match status {
        Status::Active => iced::Color::TRANSPARENT,
        Status::Hovered | Status::Opened { .. } => p.raised,
    };
    Style {
        text_color: p.ink,
        placeholder_color: p.muted,
        handle_color: p.ink_2,
        background: bg.into(),
        border: Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS.control.into(),
        },
    }
}

pub fn menu(theme: &Theme) -> menu::Style {
    let p = palette(theme);
    menu::Style {
        background: p.surface.into(),
        border: Border {
            color: p.line,
            width: BORDER,
            radius: RADIUS.control.into(),
        },
        text_color: p.ink,
        selected_text_color: p.ink,
        selected_background: p.raised.into(),
        // A menu floats like a tooltip, so it gets the same shadow.
        shadow: super::container::popover_shadow(),
    }
}
