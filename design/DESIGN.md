# wiim-rs design spec

Calm, minimal and honest, in the spirit of Dieter Rams: *less, but better*.
The reference screens are in `design/screens/*.dc.html`. They are HTML/CSS, so read them
for exact values and layout, but **do not port the CSS literally**: build each screen from
iced widgets as mapped below. If PNG exports are in `design/screens/png/`, treat them as
the visual target.

## Principles

1. **Colour has a job.** The accent (orange) means only *playing*, *on* or *live*. Everything
   else is ink and greys. If a new element wants the accent, it probably doesn't need it.
2. **Controls look like what they do.** Faders, a dial and tick-marked sliders read as
   instruments. Labels are small and calm, like legends printed on hardware.
3. **Honest UI.** Show only what this device and firmware support (`wiim_proto::Capabilities`).
   Unsupported or deferred features are absent, not greyed out.
4. **Nothing decorative.** No gradients, glass or blur. No shadows except on popovers. No
   emoji, and no motion that doesn't explain a state change.
5. **Plain words.** "Switch input on signal", not "Auto-sense". "Group rooms", not "Multiroom".

## Tokens (`src/theme/tokens.rs`)

Views never contain a raw colour, size or radius. Every style function reads from these.

| Token | Light | Dark | Use |
|---|---|---|---|
| ground | `#EDECE8` | `#161615` | Window background |
| surface | `#F7F6F3` | `#1F1F1E` | Panels, cards, preset keys |
| raised | `#E2E0DB` | `#2A2A28` | Selected row, hover |
| line | `#D9D7D1` | `#34332F` | Dividers, panel borders |
| control | `#CFCDC7` | `#3A3A37` | Control outlines, slider rails |
| ink | `#1B1B1A` | `#ECEBE7` | Text, thumbs, selected segment |
| ink_2 | `#4A4946` | `#C4C2BD` | Secondary actions |
| muted | `#6B6964` | `#9A9893` | Captions and labels (meets 4.5:1 on ground and surface) |
| accent | `#E2571E` | `#F06A2B` | Play button, "on" toggles, playing dots |
| danger | `#B42318` | `#F97066` | Factory reset only |

- **Spacing:** 4, 8, 12, 16, 20, 24, 28, 32, 40. Window padding is 28 top and 40 sides.
  Sections are 28 apart.
- **Radius:** 3 (faders, cover art), 6 (controls), 10 (panels), and full circles (dial,
  play button, dots).
- **Borders:** 1 px. Panels use `line`, controls use `control`.
- **Hit targets:** at least 44 px for anything clickable.
- **Theme:** follow the OS light/dark setting by default. `Theme` is a function of state.

## Typography

Bundle **Inter** (400, 500 and 600) and set it as the default font with the application
builder's `.font(...)` and `.default_font(...)`. Never use the platform default font.

| Role | Size / weight | Notes |
|---|---|---|
| Display | 40 / 600 | Track title only |
| Title | 28 / 600 | Room name |
| Heading | 18 / 600 | Panel titles |
| Body | 14 / 400 or 500 | |
| Small | 12 / 400 | `muted` colour |
| Label | 11 / 600, uppercase | Section legends ("INPUT", "UP NEXT"). Iced can't set letter-spacing, so write the label text in uppercase. |

**Numbers that change** (volume, times, dB values) must not jitter. Iced doesn't apply
OpenType tabular figures, so put them in a fixed-width, right-aligned container.

## Iced widget mapping

| Design element | Iced |
|---|---|
| Horizontal slider (volume, seek, bass) | `slider`, styled: 2 px rail (`ink` up to the value, `control` after it), circular handle. Volume handle: 16 px, `surface` fill with a 1.5 px `ink` border. Seek handle: 12 px, solid `ink`. |
| Tick scale under volume | A `row` of 11 one-pixel `container`s with `space_between`, or a small `canvas`. |
| EQ fader | `vertical_slider`, 200 px tall, with a rectangular 28×12 handle at radius 3 and a 0 dB centre line drawn behind it. |
| Volume dial (compact) | A custom `canvas::Program`: 28 ticks across 270°, a filled knob and an accent dot. It changes with the scroll wheel and vertical drag. |
| Segmented control (input, channel) | A `row` of buttons inside a `container` with a `control` border and radius 6. The selected segment is filled with `ink` and its text is `surface`. |
| Toggle | `toggler` that is `accent` when on and `control` when off, with a white knob. |
| Tabs | Buttons in a `row`. **Iced borders apply to all four sides**, so draw the 2 px underline as a separate `container` or `rule` under the active tab, and the full-width 1 px line as a `rule`. |
| List row separators | A 1 px horizontal `rule` in `line` colour between rows. Don't use bordered rows. |
| Panels | `container` with a `surface` background, 1 px `line` border and radius 10. No shadow. |
| Icons | One stroke icon font (Lucide) at 1.5 px stroke, 18–22 px. |

Every style function handles each `Status`: Active, Hovered (`raised` background), Pressed
(`line` background with a darker border) and Disabled (text `#A9A7A1`). Focus shows a 2 px
`ink` outline, never the accent.

## Motion

Hover and press take 120 ms ease-out. Panels take 180 ms. Never bounce or spring. Sliders,
faders and the dial follow the pointer directly with no easing. Respect reduced-motion
settings.

## Screens

**Window layout:** a 220 px sidebar (wiim-rs, "3 found", ROOMS list, Group rooms, Add
device by IP), then content with the room header and tabs (Now playing · Sound · Settings).
Below about 780 px wide, the sidebar becomes a room picker at the top.

### Now playing (`Main.dc.html`)
- **Cover art** 240 px, then a format label ("WI-FI · FLAC 44.1 kHz / 16 bit"), title
  (Display), artist and album. Data comes from `getPlayerStatus` (hex-decoded) and
  `getMetaInfo`. Placeholders such as `Unknown` are shown as empty, not as text.
- **Seek bar** with elapsed time and remaining time.
- **Transport:** shuffle, prev, **play/pause** (64 px accent circle), next, repeat. A small
  accent dot under shuffle or repeat means it's on.
- **Volume:** mute button, slider with ticks, and the value. Update the UI optimistically and
  debounce `setPlayerCmd:vol:` to about 80 ms.
- **Input** segmented control (only the inputs this model has), **Presets** keys 1–6
  (`MCUKeyShortClick:N`) and the **Sleep** timer.
- **Up next** panel on the right (PlayQueue `BrowseQueue`). It moves below the player when
  the window is narrow.

### Group rooms (`Rooms.dc.html`)
- Current group panel: overall volume and Ungroup. Each member row shows the room, a LEADER
  tag on the leader, an L / Stereo / R control, a volume slider, and Remove for followers.
- Sync offset stepper in ms (`SetSyncPlayExtraDelay`).
- "Not in a group" rows with **Join [leader]**. Standby devices wake when they join.
- Saved groups as cards (`multiroom:getnamegrouplist`).

### Sound (`Sound.dc.html`)
- Equaliser panel: "Applies to [source]" picker, on/off toggle, preset chips, and 10 faders
  from 31 Hz to 16 kHz with a +12 / 0 / −12 scale and dB readouts.
- Tone (bass, treble and loudness) and Balance (L–R slider and channel mode).

### Settings (`Settings.dc.html`)
- Generated from `device_settings_config.json`, filtered by capabilities, and grouped into
  General, Audio output, Inputs, Network, Streaming and Firmware.
- Each row is a label plus one of: a value with a chevron (opens a detail view), a toggle,
  or a small action button.
- "Restart and reset" sits on its own row at the bottom. Factory reset uses `danger` and
  asks for confirmation.

### Compact remote (`Compact.dc.html`)
- A 380×680 window, dark in this mockup: room picker, small cover art, seek bar, volume
  dial, transport and preset keys.

## States not drawn yet (follow the same rules)

- **Device unreachable:** the room dot becomes a hollow `muted` ring, and a one-line notice
  with Retry appears. Don't show a modal.
- **Searching:** "Searching on 192.168.1.0/24…" in the sidebar, with no spinner bigger than
  12 px.
- **Nothing playing** (`mode: -1`): empty cover art, the source name as the title and
  transport disabled.
