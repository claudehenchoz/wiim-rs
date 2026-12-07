# Roadmap

Order chosen: **daily driver first**. Hard or partner-gated features (BLE onboarding, streaming-service
OAuth, Alexa, RoomFit) stay on the roadmap but come last. Analytics, warranty and the shop are out of
scope. See [FEATURE_MAP.md](FEATURE_MAP.md) for the command-level breakdown.

Test hardware: WiiM Amp (wired) and Audio Pro A10 MkII WiiM Edition (Wi-Fi). The Ultra/Amp
Pro/Amp Ultra family is also available.

| # | Milestone | Scope | Status |
|---|---|---|---|
| M1 | Core protocol and discovery | Workspace, `wiim-proto` (HTTP API, typed status, capability tables), `wiim-upnp` (description and SOAP), `wiim-discovery` (SSDP and mDNS), `wiim` CLI with fixture `dump` | ✅ done |
| M2 | Now Playing MVP GUI | iced app: device sidebar, manual IP, now playing (art, metadata, format), transport, seek, volume/mute, shuffle/repeat, input switch, presets, device info | ✅ done |
| M3 | Multiroom | Sidebar shows groups; join/leave/ungroup, group and member volume, mute, channel, remove, saved groups (list and activate), `wiim group …` CLI | ✅ done (sync-delay editing, saving named groups and the stereo-pair wizard moved to M7) |
| M4 | Core device settings | Settings tab generated from `device_settings_config.json` (groups and entries gated per model; unimplemented entries name their milestone); rename, sleep timer, max volume, volume steps, voice prompts, restart/factory reset with confirmation; read-only alarms, standby timers, audio output and input info; per-model input picker; `wiim settings …` CLI | ✅ done (alarm editing → M6; status LED, output switching and standby setters → M7) |
| M5 | EQ | EQ tab: per-source graphic (10-band) and parametric (12-band) EQ with response graph, on/off, built-in and custom presets (load, save, delete), balance, import/export (wiim-rs JSON and AutoEQ `ParametricEQ.txt` via clipboard); `wiim eq …` CLI including rename | ✅ done (bass/treble, loudness and L/R channel-mode PEQ → M7, they need hardware that supports them) |
| M6 | Queue and browsing (in progress) | PlayQueue view/edit (✅ Up next: view, play from a track, remove, move), preset editing (✅ move and clear in Settings), alarm editing (✅ in Settings), DLNA/UPnP media servers (✅ Library tab: browse, play a folder from a track), internet radio (✅ Library tab: radio-browser.info search, play a station), NAS/SMB. Request formats are now known from the APK (see FEATURE_MAP) | |
| M7 | Advanced audio and hardware (in progress: ✅ status light, volume light, standby timer, 12V trigger, output switching, Bluetooth output) | Stereo-pair wizard, group sync delay, saving named groups, subwoofer (wired and Sub Pro), home theater, HPF, dynamic bass, bass/treble and loudness, L/R channel-mode PEQ, Bluetooth pairing, 12V trigger, status/volume LED, audio output switching, digital filter, output voltage, input enable/auto-sense, standby timers, screen settings, streaming toggles (Cast, Squeezelite, Roon, TIDAL Connect, AudioCast), clock/time-zone sync, EQ headroom and output delay, capability gating from the device (`getFeatureCapbility`, `GetAcousticCapability`). Formats already traced: status LED (`LED_SWITCH_SET`), volume light (`VOL_LED_SWITCH_SET`), standby (`setPowerModeTime`), output switching (`setSoundCardOutputMode`), output voltage (`setAudioOutputVrms`), Bluetooth, time zone | |
| M8 | Firmware and network | OTA check/update/beta, release notes, Wi-Fi switching, static IP/DNS | |
| M9 | RoomFit | Mic capture (`cpal`), sweep playback, FFT, target curves, PEQ generation | deferred |
| M10 | Setup and services | BLE/soft-AP onboarding (`btleplug`), streaming-service browsing where APIs allow, Alexa, voice remote | deferred |

## Technical follow-ups
- **Device-reported features.** `getFeatureCapbility` lists features per device and disagrees with the
  bundled table (it reports a status light on the A10). Prefer it whenever `deviceSettingVer` ≥ 1.0.
- **Scheme selection.** Use `security` and `gc4aVer` from `getStatusEx` to pick the endpoint, as the app
  does, instead of probing 443, then 4443, then 80.
- **GENA eventing.** The GUI currently polls `getPlayerStatus` every second. Subscribing to AVTransport
  `LastChange` would give instant updates with less traffic.
- **Launch time.** In release mode the window appears in about 0.5 s on Windows, mostly wgpu
  initialisation. Measure the tiny-skia-only renderer and lazy GPU init against the 300 ms target.
- **Fixture corpus.** Capture `wiim dump` outputs (scrubbed of MAC addresses and SSIDs) for each
  model as parser regression tests.
