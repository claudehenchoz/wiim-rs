---
name: iced-ui
description: Use for any change to wiim-rs UI code (views, widgets, theme, styling or layout). Enforces the design spec in design/DESIGN.md and the screenshot check loop.
---

# iced UI work in wiim-rs

1. **Read `design/DESIGN.md` first.** For the screen you're working on, also read its
   reference in `design/screens/` (and its PNG export if there is one).
2. **iced version:** check `Cargo.toml` and use only that version's API: closure or
   `Catalog`-based styling and the `iced::application(...)` builder. Never use the old
   `StyleSheet` trait. If you're unsure of an API, check `cargo doc` or docs.rs before
   writing code.
3. **Styling rules:**
   - Colours, spacing and radii come only from `src/theme/tokens.rs`.
   - Views call named style functions in `src/theme/` (for example `button::segment`,
     `container::panel`) and contain no inline colour literals.
   - Each style function handles Active, Hovered, Pressed and Disabled.
   - The accent is only for playing, on and live states.
4. **Check visually after every UI change:**
   - Run `cargo run -- --screenshot <screen> [--dark]`, which renders the screen, saves
     `target/screens/<screen>.png` and exits.
   - Open the PNG and compare it with the reference. Check spacing, alignment, type sizes,
     colours and states.
   - Fix what differs, then repeat. Check both light and dark themes.
5. **Gallery:** when you add or change a styled widget, update the `--screenshot gallery`
   view, which shows every component in every state.
6. **Before you finish:**
   - No raw colours or pixel values in views.
   - Clickable targets are at least 44 px.
   - Changing numbers sit in fixed-width containers.
   - Unsupported features are hidden.
