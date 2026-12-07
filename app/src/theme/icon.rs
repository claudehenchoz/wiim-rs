//! Lucide stroke icons (ISC, see `assets/fonts/Lucide-LICENSE.txt`), drawn from the bundled
//! icon font. Codepoints are from lucide-static 1.88.0 `font/codepoints.json`.

use iced::font::Family;
use iced::widget::text::{LineHeight, Shaping, Text};
use iced::{Font, Pixels};

pub const FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/lucide.ttf");

pub const LUCIDE: Font = Font {
    family: Family::Name("lucide"),
    ..Font::DEFAULT
};

/// Icon sizes (the spec allows 18–22 px).
/// Chevrons inside rows.
pub const TINY: f32 = 16.0;
pub const SMALL: f32 = 18.0;
pub const REGULAR: f32 = 20.0;
pub const LARGE: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    Muted,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Plus,
    Close,
    Power,
    Restart,
    Sleep,
    Link,
    Unlink,
    Settings,
    Sliders,
    Speaker,
    Wifi,
    Bluetooth,
    Queue,
    Search,
}

impl Icon {
    pub const fn codepoint(self) -> char {
        match self {
            Self::Play => '\u{e13c}',
            Self::Pause => '\u{e12e}',
            Self::SkipBack => '\u{e15f}',
            Self::SkipForward => '\u{e160}',
            Self::Shuffle => '\u{e15e}',
            Self::Repeat => '\u{e146}',
            Self::RepeatOne => '\u{e1fd}',
            Self::Volume => '\u{e1ab}',
            Self::Muted => '\u{e1ac}',
            Self::ChevronRight => '\u{e06f}',
            Self::ChevronDown => '\u{e06d}',
            Self::ChevronUp => '\u{e070}',
            Self::Plus => '\u{e13d}',
            Self::Close => '\u{e1b2}',
            Self::Power => '\u{e140}',
            Self::Restart => '\u{e148}',
            Self::Sleep => '\u{e11e}',
            Self::Link => '\u{e102}',
            Self::Unlink => '\u{e19c}',
            Self::Settings => '\u{e154}',
            Self::Sliders => '\u{e29a}',
            Self::Speaker => '\u{e166}',
            Self::Wifi => '\u{e1ae}',
            Self::Bluetooth => '\u{e05c}',
            Self::Queue => '\u{e2e0}',
            Self::Search => '\u{e151}',
        }
    }
}

/// The icon as a text widget at `size` px. Colour comes from the surrounding style.
pub fn icon<'a>(i: Icon, size: impl Into<Pixels>) -> Text<'a> {
    iced::widget::text(i.codepoint().to_string())
        .font(LUCIDE)
        .size(size)
        .line_height(LineHeight::Relative(1.0))
        .shaping(Shaping::Basic)
}
