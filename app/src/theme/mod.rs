//! The wiim-rs look (`design/DESIGN.md`): tokens, fonts and a named style function for
//! every widget in the spec's mapping table. Views pick styles from here and never use a
//! raw colour, size or radius.

pub mod button;
pub mod container;
pub mod dial;
pub mod icon;
pub mod pick_list;
pub mod progress;
pub mod rule;
pub mod scrollable;
pub mod slider;
pub mod text;
pub mod text_input;
pub mod toggler;
pub mod tokens;
pub mod widget;

use iced::font::{Family, Weight};
use iced::{Color, Font, Theme};
use std::sync::LazyLock;
use tokens::Palette;

/// Inter 400, 500 and 600 (SIL OFL 1.1, see `assets/fonts/Inter-LICENSE.txt`).
pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
];

const fn inter(weight: Weight) -> Font {
    Font {
        family: Family::Name("Inter"),
        weight,
        ..Font::DEFAULT
    }
}

/// The default font (Inter 400).
pub const INTER: Font = inter(Weight::Normal);
pub const INTER_MEDIUM: Font = inter(Weight::Medium);
pub const INTER_SEMIBOLD: Font = inter(Weight::Semibold);
/// Hex values and code samples in the gallery only.
pub const MONO: Font = Font::MONOSPACE;

/// Light or dark. Follows the OS unless forced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

impl From<iced::theme::Mode> for Mode {
    fn from(m: iced::theme::Mode) -> Self {
        match m {
            iced::theme::Mode::Dark => Self::Dark,
            _ => Self::Light,
        }
    }
}

fn build(name: &'static str, p: &Palette) -> Theme {
    Theme::custom(
        name,
        iced::theme::Palette {
            background: p.ground,
            text: p.ink,
            // iced's built-in styles use `primary` for selection; ours is ink, not accent.
            primary: p.ink,
            success: p.accent,
            warning: p.accent,
            danger: p.danger,
        },
    )
}

static LIGHT_THEME: LazyLock<Theme> = LazyLock::new(|| build("wiim-rs light", &tokens::LIGHT));
static DARK_THEME: LazyLock<Theme> = LazyLock::new(|| build("wiim-rs dark", &tokens::DARK));

/// The iced theme for `mode`. `Theme` is a function of state.
pub fn theme(mode: Mode) -> Theme {
    match mode {
        Mode::Light => LIGHT_THEME.clone(),
        Mode::Dark => DARK_THEME.clone(),
    }
}

/// The token palette behind an iced theme built by [`theme`].
pub fn palette(theme: &Theme) -> &'static Palette {
    if theme.extended_palette().is_dark {
        &tokens::DARK
    } else {
        &tokens::LIGHT
    }
}

/// `a` moved towards `b` by `t` (0–1). Used only to derive hover/press shades of the
/// accent, which has no "raised" counterpart.
pub(crate) fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
