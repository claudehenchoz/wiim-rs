<img src="app/assets/icon/icon-256.png" width="96" alt="wiim-rs icon">

# wiim-rs

wiim-rs is a desktop application that controls WiiM and other LinkPlay-based streamers,
amplifiers and speakers. It runs on Windows, Linux and macOS. It is written in Rust.

The WiiM Home application for phones is the reference. The aim is to do the same work from a
computer, with a window that opens immediately and controls that respond immediately.

![The Now playing screen with three rooms](docs/images/now-playing.png)

*The screenshot shows the built-in sample rooms (`--demo`).*

## What wiim-rs does

- It finds the devices on your network. You can also add a device by its IP address.
- It shows each device as a room. It shows what the room plays and lets you control it.
- It changes the sound: equaliser, balance, inputs and outputs.
- It changes the device settings that you use most.
- It joins rooms into groups that play the same music.

wiim-rs speaks directly to the devices on the local network. It does not use a cloud service
or an account.

## Functions that are available now

### Rooms

- Automatic search (SSDP and mDNS). The search takes about four seconds, and rooms show as
  soon as they answer.
- wiim-rs remembers your rooms. At the next start it shows them immediately and opens the
  room that you used last.
- A compact remote control shows when the window is narrower than 480 px.
- Light and dark themes. The theme follows the operating system.

### Now playing

- Cover art, title, artist, album and audio format.
- Play, pause, next, previous, seek, shuffle and repeat.
- Volume and mute.
- Input selection. Only the inputs that the model has are shown.
- Presets and the sleep timer.
- Up next: see the queue, play from a track, move a track, remove a track.

### Library

- Media servers (UPnP/DLNA): browse the folders and play a folder from a track.
- Internet radio: search the radio-browser.info directory and play a station.

### Sound

- Graphic equaliser (10 bands) and parametric equaliser (12 bands) with a response graph.
- Equaliser settings for each source.
- Built-in presets and your own presets: load, save and delete.
- Import and export through the clipboard, as wiim-rs JSON or AutoEQ `ParametricEQ.txt`.
- Balance.

### Multiroom

- Join a room to a group, remove it, or dissolve the group.
- Group volume and the volume, mute and channel of each member.
- Start a group that the device has saved.

### Settings

- Name, maximum volume, volume steps and voice prompts.
- Presets: move and clear. Alarms: add, change and delete.
- Status light, volume light and standby timer.
- Audio output selection, 12 V trigger, and Bluetooth output to headphones or a speaker.
- Restart and factory reset, each with a confirmation.

wiim-rs hides a setting when the model does not support it.

### Keyboard

| Key | Function |
|---|---|
| Space | Play or pause |
| Ctrl + Right, Ctrl + Left | Next track, previous track |
| Up, Down | Volume up, volume down |
| M | Mute |
| Ctrl + 1 to Ctrl + 4 | Now playing, Library, Sound, Settings |
| Ctrl + G | Group rooms |
| F5 | Search for rooms again |
| Esc | Cancel or close |

On macOS, use Cmd where the table shows Ctrl.

## Functions that are not available yet

These functions are in the [roadmap](docs/ROADMAP.md). Their order can change.

**Planned next**

- Music on a network share (NAS/SMB).
- Stereo pairs, named groups and the group sync delay.
- Subwoofer, bass and treble, loudness, and a separate parametric equaliser for the left and
  right channels.
- More hardware settings: digital filter, output voltage, input options and screen settings.
- Firmware updates and network settings (Wi-Fi, static IP address).

**Planned later**

- RoomFit room correction.
- First-time setup of a new device.
- Browsing of streaming services, Alexa and the voice remote. Some of these need agreements
  with the service providers, so they are possibly not feasible.

**Not planned**

- Analytics, warranty registration and the shop.

## Limits

- The computer and the devices must be on the same local network.
- The automatic search needs multicast. If your network blocks multicast, add the device by
  its IP address.
- wiim-rs reads the device state one time each second. A change that you make on the device
  shows in wiim-rs after a maximum of one second.
- The tests use a WiiM Amp and an Audio Pro A10 MkII WiiM Edition. Other LinkPlay models can
  behave differently, because the firmware is not the same on all models.
- Development and daily use are on Windows. The automatic checks build and test wiim-rs on
  Linux and macOS also.

## Install

Each release has these files. Use the file for your system.

| System | File | How to use it |
|---|---|---|
| Windows | `wiim-rs-<version>-windows-x64-setup.exe` | Run the installer. It installs for your user account and needs no administrator rights. |
| Windows | `wiim-rs-<version>-windows-x64-portable.zip` | Extract the folder and start `wiim-rs.exe`. Nothing is installed. |
| Linux | `wiim-rs-<version>-x86_64.AppImage` | Make the file executable, then start it. |
| Linux | `wiim-rs-<version>-linux-x86_64.tar.gz` | Extract the folder and start `wiim-rs`. |
| macOS | `wiim-rs-<version>-macos-universal.dmg` | Open the disk image and move wiim-rs to Applications. |
| macOS | `wiim-rs-<version>-macos-universal.tar.gz` | Extract the folder and start `wiim-rs` from a terminal. |

`SHA256SUMS.txt` has the checksums of the files.

The files have no paid code signature. Thus the first start shows a warning:

- Windows: select **More info**, then **Run anyway**.
- macOS: try to open the application one time. Then go to **System Settings**, **Privacy &
  Security**, and select **Open Anyway**. macOS also asks for permission to find devices on
  your local network. Give this permission.

## Build

You can also build wiim-rs from the source code.

1. Install the stable Rust toolchain from <https://rustup.rs>.
2. On Linux only, install the libraries for the window system. On Debian or Ubuntu:

   ```sh
   sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libvulkan-dev pkg-config
   ```

3. Get the source code and go to its folder.
4. Build the release version:

   ```sh
   cargo build --release -p wiim-rs -p wiim-cli
   ```

5. Start the application. The programs are in `target/release`:
   - `wiim-rs` is the desktop application.
   - `wiim` is the command-line tool.

To build and start the application in one step, use `cargo run --release`.

### Options

| Option | Function |
|---|---|
| `--demo` | Show sample rooms. No devices are necessary. |
| `--dark`, `--light` | Use this theme and ignore the operating system. |
| `--size WxH` | Set the window size, for example `--size 420x720`. |
| `WIIM_RS_RENDERER=gpu` | Draw with the graphics card. The default is the software renderer, which starts faster. |
| `RUST_LOG=debug` | Write each request to the terminal. |

## Command-line tool

`wiim` does the same work from a terminal. It is also the tool to examine a device.

```sh
wiim discover                 # find the devices
wiim player <ip>              # show what plays
wiim vol <ip> 30              # set the volume
wiim group show <ip>          # show the group members and saved groups
wiim settings show <ip>       # show the settings and what the model supports
wiim eq show <ip> -s wifi     # show the equaliser for a source
wiim queue show <ip>          # show the queue
wiim radio search <name>      # find radio stations
wiim raw <ip> <command>       # send any HTTP API command
```

Use `wiim --help` to see all commands.

## For developers

The workspace has these crates:

| Crate | Function |
|---|---|
| `crates/wiim-proto` | The LinkPlay HTTP API: commands, typed answers and the capability tables for each model |
| `crates/wiim-upnp` | A small UPnP client: queue, presets, alarms and media servers |
| `crates/wiim-discovery` | Device search with SSDP and mDNS |
| `crates/wiim-radio` | The radio-browser.info station directory |
| `app` | The desktop application `wiim-rs` (iced) |
| `wiim-cli` | The command-line tool `wiim` |

More information:

- [Feature map](docs/FEATURE_MAP.md): how WiiM Home speaks to the devices, command by command.
- [Roadmap](docs/ROADMAP.md): the milestones and their status.
- [Design](design/DESIGN.md): the rules for the user interface.
- [CLAUDE.md](CLAUDE.md): the architecture and the checks that each change must pass.

## Licence

MIT or Apache-2.0, at your option.

wiim-rs is an independent project. It has no connection with WiiM or Linkplay.
