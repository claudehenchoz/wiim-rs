//! Rules: 1 px `line` separators between list rows and under the tab bar.

use super::palette;
use iced::Theme;
use iced::widget::rule::{FillMode, Style};

pub fn line(theme: &Theme) -> Style {
    Style {
        color: palette(theme).line,
        radius: 0.0.into(),
        fill_mode: FillMode::Full,
        snap: true,
    }
}
