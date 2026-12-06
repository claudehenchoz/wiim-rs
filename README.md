# wiim-rs

A fast, cross-platform (Windows / Linux / macOS) desktop controller for WiiM and other LinkPlay-based
streamers, amps and speakers, written in Rust. The goal is feature parity with the WiiM Home mobile
app; see [docs/IDEA.md](docs/IDEA.md).

- [Feature map](docs/FEATURE_MAP.md): what WiiM Home does and how it talks to devices
- [Roadmap](docs/ROADMAP.md)

## Workspace

| Crate | Purpose |
|---|---|
| `crates/wiim-proto` | LinkPlay HTTP API client (`httpapi.asp`), typed responses, per-model capability tables |
| `crates/wiim-upnp` | Minimal UPnP description and SOAP client (AVTransport, RenderingControl, WiiM PlayQueue) |
| `crates/wiim-discovery` | SSDP and mDNS discovery, confirmed with `getStatusEx` |
| `app` | `wiim-rs` desktop GUI (iced) |
| `wiim-cli` | `wiim` command-line tool for debugging and fixture capture |

## Usage

```sh
cargo run --release -p wiim-rs            # GUI
cargo run -p wiim-cli -- discover         # list devices
cargo run -p wiim-cli -- player <ip>      # what's playing
cargo run -p wiim-cli -- vol <ip> 30
cargo run -p wiim-cli -- raw <ip> EQGetList   # any httpapi command
cargo run -p wiim-cli -- group show <ip>  # multiroom members and saved groups
cargo run -p wiim-cli -- settings show <ip>   # settings and what the model supports
cargo run -p wiim-cli -- eq show <ip> -s wifi    # EQ for a source; also load/save/import/export
cargo run -p wiim-cli -- dump <ip>        # capture read-only responses as fixtures
```

Set `RUST_LOG=debug` to trace requests. The computer must be on the same LAN as the devices, and
multicast must be allowed for discovery. Otherwise, add a device by IP.
