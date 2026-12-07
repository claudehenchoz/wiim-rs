//! Design tokens: the only place colours, spacing, radii and sizes are defined
//! (`design/DESIGN.md` → Tokens). Views and style functions read from here.

use iced::Color;

const fn hex(rgb: u32) -> Color {
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// One theme's colours.
///
/// The first ten fields are the spec's palette. The last four are state colours the
/// reference screens use (`Tokens.dc.html` button states, the toggle knob); they are kept
/// here so no style function has to invent a raw value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Window background.
    pub ground: Color,
    /// Panels, cards, preset keys.
    pub surface: Color,
    /// Selected row, hover.
    pub raised: Color,
    /// Dividers, panel borders.
    pub line: Color,
    /// Control outlines, slider rails.
    pub control: Color,
    /// Text, thumbs, selected segment.
    pub ink: Color,
    /// Secondary actions.
    pub ink_2: Color,
    /// Captions and labels (4.5:1 on ground and surface).
    pub muted: Color,
    /// Play, on, live, nothing else.
    pub accent: Color,
    /// Destructive confirmations only (factory reset, delete, clear, forget).
    pub danger: Color,
    /// Border of a pressed control.
    pub pressed_border: Color,
    /// Border of a disabled control.
    pub disabled_border: Color,
    /// Text of a disabled control.
    pub disabled_text: Color,
    /// Toggle knob (white in both themes).
    pub knob: Color,
    /// Tick marks under the volume slider.
    pub tick: Color,
}

pub const LIGHT: Palette = Palette {
    ground: hex(0xEDECE8),
    surface: hex(0xF7F6F3),
    raised: hex(0xE2E0DB),
    line: hex(0xD9D7D1),
    control: hex(0xCFCDC7),
    ink: hex(0x1B1B1A),
    ink_2: hex(0x4A4946),
    muted: hex(0x6B6964),
    accent: hex(0xE2571E),
    danger: hex(0xB42318),
    pressed_border: hex(0xB5B3AD),
    disabled_border: hex(0xDDDBD5),
    disabled_text: hex(0xA9A7A1),
    knob: hex(0xFFFFFF),
    tick: hex(0xB5B3AD),
};

pub const DARK: Palette = Palette {
    ground: hex(0x161615),
    surface: hex(0x1F1F1E),
    raised: hex(0x2A2A28),
    line: hex(0x34332F),
    control: hex(0x3A3A37),
    ink: hex(0xECEBE7),
    ink_2: hex(0xC4C2BD),
    muted: hex(0x9A9893),
    accent: hex(0xF06A2B),
    danger: hex(0xF97066),
    // Dark counterparts of the light state colours: same steps away from `line`/`ground`.
    pressed_border: hex(0x55534F),
    disabled_border: hex(0x2C2B29),
    disabled_text: hex(0x5F5E5A),
    knob: hex(0xFFFFFF),
    tick: hex(0x55534F),
};

/// The spacing scale (4 px grid).
pub const SPACE: [f32; 9] = [4., 8., 12., 16., 20., 24., 28., 32., 40.];
pub const SP4: f32 = SPACE[0];
pub const SP8: f32 = SPACE[1];
pub const SP12: f32 = SPACE[2];
pub const SP16: f32 = SPACE[3];
pub const SP20: f32 = SPACE[4];
pub const SP24: f32 = SPACE[5];
pub const SP28: f32 = SPACE[6];
pub const SP32: f32 = SPACE[7];
pub const SP40: f32 = SPACE[8];

/// Window padding: 28 top, 40 sides.
pub const WINDOW_PAD_TOP: f32 = SP28;
pub const WINDOW_PAD_X: f32 = SP40;
/// Gap between sections.
pub const SECTION_GAP: f32 = SP28;

#[derive(Debug, Clone, Copy)]
pub struct Radii {
    /// Faders, cover art.
    pub fader: f32,
    /// Controls.
    pub control: f32,
    /// Panels.
    pub panel: f32,
}

pub const RADIUS: Radii = Radii {
    fader: 3.,
    control: 6.,
    panel: 10.,
};

/// Border width of panels and controls.
pub const BORDER: f32 = 1.0;
/// Focus outline width (always `ink`, never the accent).
pub const FOCUS: f32 = 2.0;
/// Minimum size of anything clickable.
pub const HIT: f32 = 44.0;

/// Type sizes (`design/DESIGN.md` → Typography).
pub mod size {
    /// Track title only.
    pub const DISPLAY: f32 = 40.0;
    /// Room name.
    pub const TITLE: f32 = 28.0;
    /// Panel titles.
    pub const HEADING: f32 = 18.0;
    /// The live value next to a slider (volume "32").
    pub const VALUE: f32 = 16.0;
    /// The app name in the sidebar.
    pub const BRAND: f32 = 15.0;
    pub const BODY: f32 = 14.0;
    /// Button and list-row text (the reference screens use 13).
    pub const CONTROL: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
    /// The volume value inside the dial.
    pub const DIAL_VALUE: f32 = 34.0;
    /// Uppercase section legends.
    pub const LABEL: f32 = 11.0;
}

/// Fixed component dimensions from the reference screens.
pub mod dim {
    /// The reference window, the compact remote's window, and the smallest window.
    pub const WINDOW: (f32, f32) = (1280.0, 920.0);
    pub const WINDOW_COMPACT: (f32, f32) = (380.0, 680.0);
    pub const WINDOW_MIN: (f32, f32) = (360.0, 480.0);
    /// Pages stop growing at this content width; wider windows leave space on the right.
    pub const CONTENT_MAX: f32 = 1120.0;
    /// Padding inside every panel.
    pub const PANEL_PAD: f32 = super::SP20;
    /// Vertical padding of a list row's text (rows are at least `HIT` tall).
    pub const ROW_PAD: f32 = super::SP12;
    pub const SIDEBAR: f32 = 220.0;
    pub const COVER: f32 = 240.0;
    /// Cover art on very wide windows, and the content width where it applies.
    pub const COVER_LARGE: f32 = 320.0;
    pub const COVER_LARGE_FROM: f32 = 1040.0;
    /// Below this player width the cover sits above the track text.
    pub const TRACK_STACK: f32 = 520.0;
    /// Below this page width group rows stack their controls under the name.
    pub const ROOMS_STACK: f32 = 620.0;
    /// The parametric EQ's response plot: height and the dB shown either side of 0.
    pub const PEQ_GRAPH: f32 = 200.0;
    pub const PEQ_GRAPH_DB: f64 = 15.0;
    /// Points along the plotted response curve.
    pub const PEQ_GRAPH_POINTS: usize = 240;
    /// Tooltips appear after this many milliseconds.
    pub const TIP_DELAY_MS: u64 = 450;
    /// The disc and hub drawn on empty cover art.
    pub const COVER_DISC: f32 = 120.0;
    pub const COVER_HUB: f32 = 16.0;
    /// Room status dot in the sidebar, "current track" dot in Up next.
    pub const ROOM_DOT: f32 = 8.0;
    pub const QUEUE_DOT: f32 = 6.0;
    /// An alarm's time ("07:00") in the Alarms editor.
    pub const ALARM_TIME: f32 = 56.0;
    /// Preset number in the Presets editor.
    pub const PRESET_NUMBER: f32 = 24.0;
    /// Track length in Up next ("1:02:03" fits).
    pub const QUEUE_TIME: f32 = 56.0;
    /// Below this window width the sidebar becomes a room picker at the top.
    pub const NARROW: f32 = 780.0;
    /// Below this content width Up next moves under the player.
    pub const PLAYER_MIN: f32 = 500.0;
    pub const QUEUE_MIN: f32 = 260.0;
    pub const PLAY: f32 = 64.0;
    /// Slider rail thickness.
    pub const RAIL: f32 = 2.0;
    /// Volume handle diameter and border.
    pub const VOLUME_HANDLE: f32 = 16.0;
    pub const VOLUME_HANDLE_BORDER: f32 = 1.5;
    /// Seek handle diameter.
    pub const SEEK_HANDLE: f32 = 12.0;
    /// EQ fader: track height, handle width × height.
    pub const FADER_HEIGHT: f32 = 200.0;
    /// Width of the +12 / 0 / −12 scale left of the faders.
    pub const FADER_SCALE: f32 = 28.0;
    /// Height of the dB readout above each fader.
    pub const FADER_VALUE: f32 = 16.0;
    /// The Group rooms page's maximum content width.
    pub const ROOMS_MAX: f32 = CONTENT_MAX;
    /// The Group rooms introduction's maximum width.
    pub const ROOMS_INTRO: f32 = 520.0;
    /// The L / Stereo / R control in a group member row.
    pub const ROOM_CHANNEL: f32 = 160.0;
    /// The Remove column in a group row.
    pub const ROOM_REMOVE: f32 = 80.0;
    /// Saved-group cards sit side by side at least this wide.
    pub const ROOM_CARD_MIN: f32 = 240.0;
    /// A settings row (the reference's 48 px minimum).
    pub const SETTINGS_ROW: f32 = 48.0;
    /// Settings panels sit two abreast when both get at least this width.
    pub const SETTINGS_PANEL_MIN: f32 = 380.0;
    /// The PEQ filter-type picker.
    pub const PEQ_TYPE: f32 = 128.0;
    /// A frequency readout ("12.5 kHz") or a balance readout ("Centre").
    pub const PEQ_FREQ: f32 = 60.0;
    /// The "Save current as…" field.
    pub const SAVE_FIELD: f32 = 200.0;
    /// The centre mark behind a centred slider.
    pub const CENTRE_TICK: f32 = 10.0;
    pub const FADER_HANDLE_W: f32 = 28.0;
    pub const FADER_HANDLE_H: u16 = 12;
    /// Toggle height (width is twice this).
    pub const TOGGLE: f32 = 20.0;
    /// Ticks under the volume slider.
    pub const TICKS: usize = 11;
    pub const TICK_HEIGHT: f32 = 5.0;
    /// Width of the box that holds a changing number (e.g. "100", "-2:31", "+12.0").
    pub const NUMBER: f32 = 44.0;
    /// The volume dial (compact remote), ticks included.
    pub const DIAL: f32 = 180.0;
    /// Dial ticks: length and width.
    pub const DIAL_TICK: f32 = 9.0;
    pub const DIAL_TICK_WIDTH: f32 = 2.0;
    /// Gap between the dial's outer edge and its knob.
    pub const DIAL_KNOB_INSET: f32 = 22.0;
    /// Distance from the knob's edge to the centre of its accent dot.
    pub const DIAL_DOT_INSET: f32 = 14.0;
    /// Compact remote: cover art, its disc, and the play button.
    pub const COMPACT_COVER: f32 = 64.0;
    pub const COMPACT_DISC: f32 = 30.0;
    pub const PLAY_COMPACT: f32 = 56.0;
    /// Windows narrower than this show the compact remote.
    pub const COMPACT_MAX: f32 = 480.0;
    pub const DIAL_TICKS: usize = 28;
    /// Small "on" dot under shuffle/repeat.
    pub const DOT: f32 = 4.0;
}
