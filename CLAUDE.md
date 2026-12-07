# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

wiim-rs is a cross-platform Rust desktop controller for WiiM / LinkPlay devices, aiming at parity with
the WiiM Home Android app. `docs/FEATURE_MAP.md` records how the app talks to devices: the commands,
their payload formats and the REA evidence for them. `docs/ROADMAP.md` tracks the milestones. Read the
feature map before adding a command. Formats there were confirmed from the APK or against hardware.

UI work follows design/DESIGN.md; use the iced-ui skill.

## Commands

The CI job (`.github/workflows/ci.yml`, run on Windows, Linux and macOS) runs these, and they must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p wiim-rs -p wiim-cli
```

- `.github/workflows/release.yml` builds the release files when a tag `v<version>` is pushed (the version must match `Cargo.toml`): a Windows installer (NSIS, `packaging/windows/installer.nsi`) and portable zip, a Linux tar.gz and AppImage (`packaging/linux/package.sh`), and a macOS universal disk image and tar.gz (`packaging/macos/package.sh`). "Run workflow" builds them without a release. Packaging output goes to `dist/` (ignored).
- Run one crate's tests with `cargo test -p wiim-proto`.
- Run a single test with `cargo test -p wiim-proto eq::tests::mode_values_match_the_app`.
- Run the GUI with `cargo run` (`app` is the workspace's default member, so build and test the whole workspace with `--workspace`).
- `cargo run -- --screenshot <screen> [--dark]` renders a screen, saves `target/screens/<screen>[-dark].png` and exits.
  - Screens: `now-playing`, `library`, `sound`, `settings`, `rooms`, `compact` and `gallery`.
  - Any window narrower than 480 px shows the compact remote.
  - Screenshots of device screens use built-in demo rooms; `--live` uses the real devices
    (never commit those images).
  - `--screen <screen>` opens the GUI on that screen instead.
  - Device screens wait about 8 s for discovery before capturing.
- `WIIM_RS_TAB=settings|eq|peq` still selects the opening tab.
- `wiim` is the debug CLI (`cargo run -p wiim-cli -- <cmd>`). Useful commands:
  - `discover`, `status <ip>` and `player <ip>`.
  - `raw <ip> <httpapi command>` sends any command; use it to probe firmware.
  - `settings show <ip>`, `eq show <ip> -s <source>`, `queue show <ip>`, `presets show <ip>`, `alarms show <ip>`, `media servers` / `media browse <server> [id]`, and `radio search <query>`.
  - `dump <ip>` records read-only responses as fixtures.
  - `bench <ip>` times read-only requests to one device (cold and warm, in sequence and in parallel).
- Set `RUST_LOG=debug` to log every request URL.
- `WIIM_RS_TIMING=1` prints the GUI's start-up milestones (first view, first room, first poll, loads) to stderr.
- The GUI draws with iced's software renderer, which starts in about 80 ms; the GPU renderer needs about 770 ms before the first frame. `WIIM_RS_RENDERER=gpu` selects the GPU.

## Architecture

Cargo workspace, edition 2024:

- **`crates/wiim-proto`**: the LinkPlay HTTP API (`https://<ip>/httpapi.asp?command=…`).
  - **`Command` (command.rs)** is the single typed list of commands. `to_command_string()` renders the wire format. Add new commands there, not as ad-hoc strings.
  - **Endpoint probing.** `Client` (client.rs) asks https:443, https:4443 and http:80 together with a read-only probe and remembers the endpoint that answered. It accepts self-signed certificates.
  - **One request at a time per device.** A request on an open connection takes about 5 ms; a new connection costs a TLS handshake of about 170 ms on the device. So `Client` queues requests and they share one connection: 20 in sequence take about 0.1 s, 20 in parallel over 1 s. Don't work around the queue with extra clients; build one `reqwest::Client` (`Client::default_http()`) and share it.
  - **Errors.** `send_raw` turns `Failed`, `unknown command` and `{"status":"Failed"}` into `Error::Rejected`, so typed getters never parse a failure into an empty default struct.
  - **Firmware encoding.** Firmware hex-encodes titles and sends most numbers as strings. `lenient.rs` has serde helpers for that, and types.rs uses them.
  - **Capabilities.** `capability.rs` gates features per model using `data/device_settings_config.json` and `data/device_config_info.json`, both extracted from the APK and loaded with `include_str!`. Entries are keyed by the firmware `project` from `getStatusEx`. `SettingType::planned_milestone` marks entries that are not implemented yet.
  - **Domain modules.** `eq.rs` (EQ v2 per source and per LV2 plugin, with JSON command bodies, preset import/export and response math) and `settings.rs` hold the domain types.
- **`crates/wiim-upnp`**: a minimal UPnP description and SOAP client (AVTransport, RenderingControl, the vendor PlayQueue service) on port 49152, built on quick-xml. `queue.rs` reads and edits the queue the device is playing (`CurrentQueue`). `presets.rs` reads and rewrites the preset list (`GetKeyMapping` / `SetKeyMapping`), keeping each key's body verbatim. `alarms.rs` reads and writes alarms (`GetAlarmQueue` / `SetAlarmQueue`); alarm times go to the device in UTC. `media.rs` browses media servers (ContentDirectory) and plays a folder (or a radio station, `play_station`) by sending the WiiM app's queue document to `CreateQueue`. UPnP calls open a new connection each time, because the device drops idle keep-alive connections; they all share one client, `wiim_upnp::shared_http()`.
- **`crates/wiim-radio`**: the radio-browser.info station directory (search, most listened). The WiiM app's own catalogues need vendor keys.
- **`crates/wiim-discovery`**: SSDP M-SEARCH plus mDNS `_linkplay._tcp`. Each hit is confirmed with `getStatusEx` (the UPnP description is read alongside, never waited for) and deduplicated by UUID. `discover` takes the caller's HTTP client and addresses to ask directly; each `Found` carries the `Client` that confirmed it, with its connection open. `media_servers` streams UPnP media servers (SSDP `MediaServer:1`) as they answer.
- **`app`** (binary `wiim-rs`): iced 0.14, Elm-style.
  - **Theme.** `src/theme/` is the design system:
    - `tokens.rs` holds the light and dark palettes, spacing, radii, type sizes and component dimensions.
    - Named style functions live in `button`, `container`, `slider`, `toggler`, `rule` and `text`.
    - `widget.rs` builds the mapping-table composites: segmented control, tabs, fader, ticks, toggle, icon and play buttons, and fixed-width numbers. `dial.rs` is the volume-dial canvas.
    - `icon.rs` holds the Lucide codepoints.
    - Inter (400, 500, 600) and Lucide are bundled in `assets/fonts/`. Inter is the default font.
    - The theme follows the OS unless forced with a flag.
  - **Icon.** `assets/icon/make_icon.py` draws the icon (the volume dial) and writes `icon.ico` and the PNGs; run it after changing the drawing. `build.rs` embeds the `.ico` in `wiim-rs.exe`, and `main.rs` sets the window icon.
  - **Gallery.** `gallery.rs` is the component gallery. Its left page reproduces `design/screens/png/Tokens.png`; its right page shows every widget and every button style in every state.
  - **State and messages.** `app.rs` owns the `App` state, `Message` and `update`. Every device I/O runs as a `Task`, and the window opens before any network call.
  - **Views.** `view.rs` holds the layout and Now Playing. `settings.rs` and `eq.rs` are the tabs. `queue.rs` is Up next; it reloads the queue whenever the track changes. `presets.rs` and `alarms.rs` are the Presets and Alarms editors in Settings. `library.rs` is the Library tab (media servers and radio). `bluetooth.rs` is the Bluetooth output editor (scan, connect, forget) in Settings.
  - **Tab modules.** A tab module extends `App` with its own `impl App` block and nests its messages (for example `Message::Eq(EqMsg)`).
  - **Polling.** The GUI polls `getPlayerStatus` once a second; GENA events are not implemented.
    Every command bumps `poll_epoch`, and a poll answer from an older epoch is dropped, so a
    stale read can't undo an optimistic change.
  - **Feedback.** `App::info` and `App::fail` show a `Notice` that clears itself; there is no
    status line. A failed load sets a `*_failed` flag and the view shows a Retry note.
  - **Input.** One `event::listen_with` subscription feeds keyboard shortcuts (`App::on_key`,
    only keys no widget used) and the pointer state. Release-only sliders call
    `settle_later`, so keyboard and wheel changes are sent without a release.
  - **Formatting.** `fmt.rs` formats times, dB and balance; views don't format their own.
  - **Start-up.** `prefs.rs` keeps the last open room and the known rooms (address, endpoint, last status) in the user's config folder. `App::boot` lists those rooms before any answer and asks them directly while discovery runs; one that never answers is dropped when the search ends. After a room's first poll, Settings and the equaliser are read ahead (`App::prefetch`).
  - **Cover art** is decoded and scaled on a worker thread (`fetch_art`); the PEQ curve is drawn through a `canvas::Cache` (`App::eq_graph`).
- **`wiim-cli`** (binary `wiim`): clap front end over the same crates.

## Working against real devices

- Firmware is inconsistent across models. Confirm any new command with `wiim raw` before relying on it.
- The EQ needs extra care:
  - The firmware stores EQ values unclamped, so the client must clamp them.
  - After an EQ write the DSP reloads, and the device refuses connections for a moment. Retry, and reload the state after a delay.
- Never commit real SSIDs, MAC addresses or IP addresses in fixtures, tests or docs.
- Never run `reboot` or `restoreToDefault` against devices during development.
