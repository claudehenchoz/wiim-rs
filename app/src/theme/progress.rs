//! A thin read-only progress line (the compact remote's track position): `ink` up to the
//! value on a `line` track, like the rails of the sliders.

use super::palette;
use iced::widget::progress_bar::Style;
use iced::{Border, Theme};

pub fn thin(theme: &Theme) -> Style {
    let p = palette(theme);
    Style {
        background: p.line.into(),
        bar: p.ink.into(),
        border: Border::default(),
    }
}
