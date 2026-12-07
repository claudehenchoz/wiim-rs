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
| danger | `#B42318` | `#F97066` | Destructive confirmations |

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

Composites in `theme/widget.rs` keep one pattern per concept. Views use them instead of
building their own:

| Concept | Builder |
|---|---|
| Text button, with or without an icon | `action`, `action_icon` (44 px tall) |
| Icon-only button in a row (move, remove) | `small_icon_button` inside `tip` |
| Chip (EQ preset, standby time, alarm day) | `chip` |
| Preset key | `key` inside `tip` (the preset name) |
| Text field | `field` (44 px tall; Enter does the same as the button beside it) |
| Loading, empty or failed line | `note`, `note_with_action` ("Couldn't read the presets." + Retry) |
| "Are you sure?" | `confirm`: a muted question, a `danger` button and a quiet Cancel |
| Slider with its value | `with_value` |
| Choice that may not fit | `choice`: segmented, or a picker when the segments don't fit |
| One-line text in a row | `one_line` (clipped; iced has no ellipsis) |
| Panel | `panel` (padding `dim::PANEL_PAD`) |

Volume-type sliders (room, group, member, alarm, maximum volume) use `slider::volume`.
Position-type sliders (seek, PEQ) use `slider::seek`.

## Behaviour

- **Changes apply at once.** A control shows its new state when it's pressed and the app
  sends the command; if the device refuses, the next poll puts the truth back. The alarm
  form is the one place a change waits for Save, and Save is the page's one `primary` button.
- **Ask first only for what can't be undone:** clear a preset, delete an alarm, delete an EQ
  preset, forget a Bluetooth device, restart, factory reset. Their buttons end in "…". The
  question replaces the row's actions; Esc cancels it. Everything else is instant.
- **Notices.** One line at the bottom of the window, on every layout. A confirmation clears
  after 5 s, an error after 10 s or on Dismiss. Errors read "Couldn't <do the thing>: <why>."
- **Loading and failing.** "Loading …" for reads and "Searching…" for discovery. A failed
  read is replaced in place by a note with Retry, never left loading.
- **Slow actions** (join, ungroup, Bluetooth connect, play a folder) show "Joining…" on the
  button and disable it until the device has settled.
- **Tooltips** name every icon-only button and give its shortcut ("Mute (M)").
- **Times** are `4:12` and `1:04:12`, with no leading zero; remaining time is `−13:09`.
- **Ctrl+click** a fader, balance or gain slider to reset it to 0. Arrow keys and Ctrl+wheel
  over a slider change it too.

| Key | Action |
|---|---|
| Space | Play / pause |
| Ctrl+Right, Ctrl+Left | Next, previous |
| Up, Down | Volume ±2 |
| M | Mute |
| Ctrl+1…4 | Now playing, Library, Sound, Settings |
| Ctrl+G | Group rooms |
| Esc | Cancel a question, close the open editor or form, leave queue Edit |
| F5 | Search again |

Shortcuts act only on keys no widget used, so typing in a field is unaffected. The mouse
wheel changes the volume over the volume slider and the dial.

## Motion

New cover art fades in over 180 ms; the old cover stays until the new one has loaded. Never
bounce or spring. Sliders, faders and the dial follow the pointer directly with no easing.
Hover and press change at once: iced 0.14's built-in widgets have no transition hook, so the
120 ms ease in the mockups is not implemented.

## Screens

**Window layout:** a 220 px sidebar (wiim-rs, "3 found", ROOMS list, Group rooms, Add
device by IP), then content with the room header and tabs (Now playing · Sound · Settings).
Below about 780 px wide, the sidebar becomes a room picker at the top, with Group rooms and
Add device as icon buttons. Below 480 px the window shows the compact remote. The smallest
window is 360×480. Page content is capped at 1120 px (`dim::CONTENT_MAX`), so wide windows
don't stretch rows.

Each screen keeps every control at every width:
- Now playing stacks the cover above the track text when the player is narrower than
  520 px, sets a long title in the Title size, and shows a 320 px cover on wide windows.
- Group rooms puts each row's controls under its name below 620 px.
- Settings goes from two columns to one; Sound puts the equaliser's controls under its title.
- The compact remote scrolls when the window is too short.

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
- "Not in a group" rows with **Join [leader]** (`secondary`; a "Join…" menu when there are
  several groups). Standby devices wake when they join.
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
- The open row stays highlighted with its chevron pointing down; its editor sits underneath.
- "Restart and reset" sits on its own row at the bottom. Both ask first; Factory reset is
  drawn in `danger`.

### Compact remote (`Compact.dc.html`)
- A 380×680 window, dark in this mockup: room picker, small cover art, seek bar, volume
  dial, transport and preset keys.

## States not drawn yet (follow the same rules)

- **Device unreachable** (two polls in a row unanswered): the room dot becomes a hollow
  `muted` ring, a one-line notice with Retry appears and transport, inputs and presets are
  disabled. Don't show a modal.
- **Follower room:** "Playing with Kitchen. Control playback there." with Open leader, on
  Now playing and Library; its queue and seek bar are read-only.
- **Searching:** "Searching on 192.168.1.0/24…" in the sidebar, with no spinner bigger than
  12 px.
- **Nothing playing** (`mode: -1`): empty cover art, the source name as the title and
  transport disabled.
