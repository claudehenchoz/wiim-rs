# WiiM Home → wiim-rs feature map

Source: static analysis of **WiiM Home 3.6.14.261119** for Android (`com.linkplay.wiimhome`, XAPK
SHA-256 `686ba431…5f5671`), done with REA. The app is native Java/Kotlin (4 DEX files, no Flutter
or React Native). No decompiler was available, so this map comes from:

- DEX string tables: command tokens, URLs, UPnP actions, class and package names
- packaged configs: `assets/device_settings_config.json` and `assets/device_config_info.json`
  (both bundled in `crates/wiim-proto/data/`)
- live checks against a WiiM Amp and an Audio Pro A10 MkII WiiM Edition (firmware 5.2)

Status legend: ✅ implemented · 🔜 planned (milestone) · ⏸ deferred

## How the app talks to devices

| Layer | Mechanism | wiim-rs |
|---|---|---|
| Discovery | SSDP `M-SEARCH` for `urn:schemas-upnp-org:device:MediaRenderer:1` (Cling stack). mDNS `_linkplay._tcp`. IP cache and subnet-scan fallback | ✅ SSDP and mDNS, confirmed via `getStatusEx`, deduped by UUID; ✅ manual IP |
| Control | `GET https://<ip>/httpapi.asp?command=<cmd>`. Self-signed TLS; also `:4443` and legacy `http://`. Replies are JSON or `OK`/`Failed` | ✅ `wiim-proto` (probes 443, then 4443, then 80, and remembers what worked) |
| Playback and queue | UPnP SOAP at `:49152/description.xml` (the app rewrites 59152 to 49152): AVTransport `rendertransport1`, RenderingControl `rendercontrol1`, ConnectionManager, the vendor service `urn:schemas-wiimu-com:service:PlayQueue:1` (`PlayQueue1`), and Tencent QPlay | ✅ description and SOAP client (`wiim-upnp`); 🔜 PlayQueue (M6); 🔜 GENA events |
| Device setup | BLE provisioning (`com.lp.ble`, FastBLE, service `0000A501-…`), soft-AP “easylink” and WPS; `wlanConnectApEx[AES]:`, `setNetworkExAES:` | ⏸ M10 |
| Cloud | `cloud-api.linkplay.com/prod/*` (OTA check/beta/release notes, radio list, warranty), `api.linkplay.com` (force update), `autoeq.wiimhome.com`, AWS IoT shadow, Freshdesk, Firebase | 🔜 OTA (M8); ⏸ the rest |

### Multiroom notes (wmrm 4.3, firmware 5.2)
- Groups run over the LAN. A member keeps its own IP (`apcli0`). `getStatusEx` on a member reports
  `group: "1"`, `master_uuid` and `master_ip`.
- In `getSlaveList` the member `type` is the hardware platform (e.g. `WiiMu-AmlogicA1`), not the project.
- After leaving a group, a member can keep reporting `mode: 99` until something new plays.
- RenderingControl also offers `MultiRoomJoinGroup(MasterInfo)` and `MultiRoomLeaveGroup` over UPnP.
  The APK also has a `multiroom:JoinGroup:IP=…` variant and a Wi-Fi-direct `ConnectMasterAp:ssid=…:chext=0:…`
  form; wiim-rs uses the router-mode HTTP form above.

### Firmware quirks we hit
- `getPlayerStatus` Title/Artist/Album are **hex-encoded UTF-8**. Most numbers arrive as strings.
- Placeholders such as `Unknown`, `unknow` and `un_known` mean "no value".
- `getStatusEx.ssid` is the device's **own hotspot** name. The joined network is `essid` (hex-encoded).
  A wired connection shows up as `eth0` set while `apcli0` is `0.0.0.0`.
- `getMetaInfo` returns `Failed` when nothing is loaded. `mode: -1` means idle.

## Feature inventory

Settings menus in the app are **data-driven**. Every entry in `device_settings_config.json` has a
`type`, a `group` and `supportProduct`/`unSupportProduct` lists keyed by the firmware
`project` (see `wiim_proto::Capabilities`).

| Area (app group) | Feature | Key commands / services | Status |
|---|---|---|---|
| Devices | List, discovery, device info, connection info | `getStatusEx` | ✅ |
| Devices | Rename | `setDeviceName:` (the client percent-escapes `#&%+`) | ✅ GUI and `wiim settings name`, verified live |
| Devices | Wi-Fi status / switch network, band, roaming, static IP, DNS, IPv6 | `wlanGetApListEx`, `wlanConnectApEx:`, `setWlanBandConfig:`, `setNetworkPreferDNS:`, `setIPV6Enable:` | 🔜 M8 |
| Devices | Standby timers, reboot, factory reset | `getPowerModeTime` (seconds: idle/standby/sleep/poweroff), `reboot`, `restoreToDefault` | ✅ standby shown (read-only; setter 🔜 M7) · ✅ reboot/reset behind a confirmation (not run live) |
| Now playing | Play/pause/next/prev, seek, volume, mute | `setPlayerCmd:{onepause,pause,resume,next,prev,seek:,vol:,mute:}` | ✅ |
| Now playing | Shuffle/repeat | `setPlayerCmd:loopmode:N` | ✅ |
| Now playing | Metadata, album art, stream format | `getPlayerStatus`, `getMetaInfo`, AVTransport `GetPositionInfo` | ✅ |
| Now playing | Input switching | `setPlayerCmd:switchmode:{wifi,bluetooth,line-in,optical,co-axial,HDMI,udisk,phono,…}`; per-model list from `getAudioInputCapbility` (`auxIn` = line in on the A10) | ✅ (picker shows only the model's inputs) |
| Now playing | Sleep timer | `setShutdown:<seconds>`, `getShutdown` (remaining seconds, `0` = off) | ✅ verified live |
| Automation | Presets (12) | `getPresetInfo`, `MCUKeyShortClick:N`; PlayQueue `SetKeyMapping`/`GetKeyMapping` | ✅ play · 🔜 edit (M6) |
| Automation | Alarms | `getAlarmClock:<0-2>` (`{"enable":"0"}` when unset) ✅ read; editing via `setAlarmClock`/PlayQueue `SetAlarmQueue` | ✅ list · 🔜 edit (M6, needs the queue) |
| Queue | View, edit and reorder the queue | PlayQueue `BrowseQueue`, `CreateQueue`, `AppendTracksInQueueEx`, `RemoveTracksInQueue`, `PlayQueueWithIndex`, `SetQueueLoopMode` | 🔜 M6 |
| Multiroom | Join, leave, ungroup, member list, member volume | `ConnectMasterAp:JoinGroupMaster:eth<masterIP>:wifi0.0.0.0` (sent to the member), `multiroom:{getSlaveList,LeaveGroup,Ungroup,SlaveVolume:<ip>:<v>}` | ✅ verified live |
| Multiroom | Member mute, channel, kick, group volume | `multiroom:{SlaveMute:<ip>:<0/1>,SlaveChannel:<ip>:<0/1/2>,SlaveKickout:<ip>}`, `setPlayerCmd:slave_vol:<v>` | ✅ (not yet exercised on hardware) |
| Multiroom | Saved ("persistent") groups: list, activate | `multiroom:getnamegrouplist` ✅ verified, `multiroom:setcurrentnamegroup:<id>` | ✅ list · activate untested |
| Multiroom | Save/edit named groups, ping test | `multiroom:savenamegrouplist:`, `NameGroupPingTest:` | 🔜 (payload format unknown) |
| Sound | Group audio delay / sync | `GetSyncPlayExtraDelay` ✅ (read), `SetSyncPlayExtraDelay:`, `multiroom:ConfigGet/Set:leadtime`, `multiroom:get/set_source_cache_time` | 🔜 set (value format unverified) |
| Sound | Stereo pair | member channel via `SlaveChannel` ✅; the leader's own channel and the pairing wizard are 🔜 | partial |
| Sound | EQ per source: on/off, active plugin, presets | Every input has its own state per DSP plugin (`caps/Eq10HP` graphic, `caps/EqNp` parametric). JSON bodies: `EQGetLV2SourceBandEx:{"source_name","pluginURI"}`, `EQChangeSourceFX:{…}` (on, makes the plugin active), `EQSourceOff:{…}`, `EQv2SourceLoad:{…,"Name"}` (returns the new state), `EQv2GetNewList:{"pluginURI"}` (`preset`/`custom`). Legacy `EQGetList`/`EQGetBand` (0–100 scale) still answer | ✅ verified live |
| Sound | Graphic 10-band and parametric 12-band EQ, save/rename/delete, import/export | `EQSetLV2SourceBand:{"pluginURI","source_name","EQBand":[{"param_name","value"}],"channelMode"}` (turns EQ on; values are stored unclamped). Graphic params `band31hz`…`band16khz` in dB; parametric `a`…`l` × `mode` (-1 off, 0 low shelf, 1 peak, 2 high shelf), `freq`, `q` (classic Q), `gain`. `EQSourceSave:{…,"Name"}`, `EQv2Rename:{"pluginURI","Name","newName"}`, `EQv2Delete:{"pluginURI","Name"}` | ✅ GUI EQ tab with response graph; import/export as wiim-rs JSON or AutoEQ `ParametricEQ.txt` (clipboard in the GUI, files in `wiim eq`); rename in the CLI. 🔜 L/R channel mode (`EQBandL`/`EQBandR`) |
| Sound | Bass/treble, loudness, balance, channel mode, virtualX, DAP | `setChannelBalance:<-1.0…1.0>` / `getChannelBalance` ✅; `EQSet:Bass:`/`EQSet:Treble:`, `EQSetLoudness:{"on":…}`, `EQGetLoudness:{}`, `EQSetChannelMode:`, `set_virtualx_enable:`, `set_soundeffect:dap:` (getters return `Failed` on the Amp and A10) | ✅ balance · 🔜 tone/loudness need an Ultra/Amp Pro-class device to verify (M7) |
| Sound | Dynamic bass, high-pass filter | `EQSetDynamicBass:{"on":1,"level":…}`, `EQGetDynamicBass` (`Failed` on Amp/A10), HPF commands | 🔜 M7 |
| Sound | Audio output mode, fixed resolution, digital filter, output voltage, max volume | `getAudioOutputCapbility`, `getActiveSoundCardOutputMode`, `getSoundCardModeSupportList` (bit depths and rates), `getNewAudioOutputHardwareMode`, `setAudioOutputHardwareMode:`, `setOutputDigitalFilterType:`, `getOutputVoltage`/`setOutputVoltage:`, `setMaxVolume:` (current value is `max_volume` in `getStatusEx`; `getMaxVolume` is unknown on 5.2) | ✅ max volume · ✅ output and capabilities shown · 🔜 switching, filter, voltage (M7) |
| Sound | Audio input enable/auto-sense/passthrough, phono gain, SPDIF noise removal, CEC | `getAudioInputCapbility`, `getAudioInputEnable` (`enable` per input), `setAudioInputEnable:`, `setHDMIAutoSenseEnable:`, `setSpdifAutoSenseEnable:`, `setAudioInputPassThroughEnable:`, `setPhonoGain:`, `setCecPowerCtrl:` | ✅ inputs listed · 🔜 enable/auto-sense (M7) |
| Sound | Room correction (RoomFit) | sweep `room_correction_sweep_3.wav`, target CSVs, `RoomCorrSet:`, `RoomCorrSetMode:`, `EQSetRCSubCal:`, `autoeq.wiimhome.com` | ⏸ M9 |
| Subwoofer | Wired sub LPF, delay, bypass, main-speaker protection | `setMRMSubLPF:`, `sub_delay:`, `setMainProtect:` | 🔜 M7 |
| Subwoofer | Wireless Sub Pro pairing | `multiroom:subwooferPair:/subwooferGetPairInfo/subwooferForget:` | 🔜 M7 |
| Home theater | Center, surround and height setup (Bar, Ultra, Amp Pro/Ultra, Ultimate) | MRM channel assignment | 🔜 M7 |
| Bluetooth | Sink/source pairing, history, latency | `startbtdiscovery:`, `getbtdiscoveryresult`, `connectbta2dpsynk:`, `getbthistory`, `set_bt_latency:` | 🔜 M7 |
| Hardware | Status/volume LED, brightness | `setLightOperationBrightConfig:`, `VOL_LED_SWITCH_SET:` (`getLightOperationBrightConfig` is unknown on firmware 5.2, so the read format needs another source) | 🔜 M7 |
| Hardware | 12V trigger, volume steps (knob/remote/CEC), prompt sounds, touch controls | `set_{button,remote,cec}_volume_step:N` / `get_…_volume_step` (`{"status":"OK","button_volume_step":2}`), `disableLowPriorityPrompt:0/1` / `getLowPriorityPromptDisable`, `setTriggeroutStatus:` (`getTriggeroutStatus` fails on Amp/A10) | ✅ volume steps, voice prompts · 🔜 trigger, touch (M7) |
| Hardware | Screen settings (Ultra/Bar): UI config, wallpaper | `set_ui_config:`, `set_ui_wallpaper_list:` | 🔜 M7 |
| Voice / streaming | Chromecast, AirPlay password, Spotify Connect, Squeezelite/LMS, Roon Ready, TIDAL Connect, HiPlay, TME Connect | `Cast:*`, `Squeezelite:*`, `SetStreamServicesCapability:` | 🔜 M7 |
| Voice / streaming | AudioCast to other speakers | `audio_cast:*` | 🔜 M7 |
| Voice / streaming | Alexa (LWA login) | `alexa*`, `setAmazonAccessToken:` | ⏸ M10 |
| Remote | WiiM Voice Remote pairing and auto-OTA | `blehidpair:`, `setMVRemoteAutoEnable:` | ⏸ M10 |
| Firmware | OTA check/update, beta, release notes | `cloud-api.linkplay.com/prod/ota/*`, `NotifyUpgradeType:firmware`, `getMvRomBurnPrecent` | 🔜 M8 |
| Browse | DLNA/UPnP media servers, NAS/SMB, local music | ContentDirectory `Browse`/`Search`, jcifs/smbj | 🔜 M6 |
| Browse | Internet radio (TuneIn, WiiM Radio, iHeart, Calm Radio) | `cloud-api.wiimhome.com/prod/radio/station/list` | 🔜 M6 |
| Browse | TIDAL, Qobuz, Amazon Music, Deezer, Spotify, Pandora, SoundCloud, Plex, YouTube, KKBox, QQ/Kugou, Presto, Nugs, … | `com.linkplay.lpms*` modules; need partner OAuth | ⏸ M10 |
| Account / app | WiiM account, extended warranty, support tickets, shop, analytics | — | ⏸ out of scope |

## Supported products
`device_config_info.json` maps firmware `project` and `pid` values to marketing names and images.
It covers WiiM Mini/Pro/Pro Plus/Ultra/Amp/Amp Pro/Amp Ultra/Sound/Sound Lite/Bar/Sub Pro/
VibeLink/CI modules, Audio Pro “W”/WiiM editions, and some third-party LinkPlay OEM products.
