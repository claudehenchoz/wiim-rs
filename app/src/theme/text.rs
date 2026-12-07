//! Typography roles and text colours.

use super::tokens::size;
use super::{INTER, INTER_MEDIUM, INTER_SEMIBOLD, palette};
use iced::Theme;
use iced::widget::text::{IntoFragment, LineHeight, Style, Text};

// ---- colours -------------------------------------------------------------------------

pub fn ink(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).ink),
    }
}

pub fn ink_2(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).ink_2),
    }
}

pub fn muted(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).muted),
    }
}

/// Playing, on or live only.
pub fn accent(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).accent),
    }
}

/// Destructive confirmations only.
pub fn danger(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).danger),
    }
}

pub fn disabled(theme: &Theme) -> Style {
    Style {
        color: Some(palette(theme).disabled_text),
    }
}

// ---- roles ---------------------------------------------------------------------------

/// 40 / 600, track title only.
pub fn display<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s)
        .size(size::DISPLAY)
        .font(INTER_SEMIBOLD)
        .line_height(LineHeight::Relative(1.1))
}

/// 28 / 600, room name.
pub fn title<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::TITLE).font(INTER_SEMIBOLD)
}

/// 18 / 600, panel titles.
pub fn heading<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s)
        .size(size::HEADING)
        .font(INTER_SEMIBOLD)
}

/// 16 / 600, the title inside a panel ("Equaliser").
pub fn panel_title<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::VALUE).font(INTER_SEMIBOLD)
}

/// 14 / 400.
pub fn body<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::BODY).font(INTER)
}

/// 14 / 500.
pub fn body_medium<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::BODY).font(INTER_MEDIUM)
}

/// 18 / 500, artist line.
pub fn subheading<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::HEADING).font(INTER_MEDIUM)
}

/// 34 / 500, the volume inside the dial.
pub fn dial_value<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s)
        .size(size::DIAL_VALUE)
        .font(INTER_MEDIUM)
        .line_height(LineHeight::Relative(1.1))
}

/// 16 / 500, the live value next to a slider.
pub fn value<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::VALUE).font(INTER_MEDIUM)
}

/// 15 / 600, the app name in the sidebar.
pub fn brand<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::BRAND).font(INTER_SEMIBOLD)
}

/// 13 / 400, text inside buttons and rows.
pub fn control<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::CONTROL).font(INTER)
}

/// 13 / 500, the selected option of a control and the label of a key.
pub fn control_medium<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::CONTROL).font(INTER_MEDIUM)
}

/// 12 / 500 in `ink`, a small live value (the dB above a fader).
pub fn small_value<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s).size(size::SMALL).font(INTER_MEDIUM)
}

/// 12 / 400 in `muted`.
pub fn small<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s)
        .size(size::SMALL)
        .font(INTER)
        .style(muted)
}

/// 11 / 600 uppercase legend in `muted` ("INPUT", "UP NEXT"). Iced has no letter-spacing,
/// so the text itself is uppercased.
pub fn label(s: &str) -> Text<'static> {
    iced::widget::text(s.to_uppercase())
        .size(size::LABEL)
        .font(INTER_SEMIBOLD)
        .style(muted)
}

/// 11 / 400 caption in `muted` (scale values, state names).
pub fn caption<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(s)
        .size(size::LABEL)
        .font(INTER)
        .style(muted)
}
