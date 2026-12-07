# WiiM Home → wiim-rs feature map

Source: static analysis of **WiiM Home 3.6.14.261119** for Android (`com.linkplay.wiimhome`,
versionCode 2026111916, minSdk 28, targetSdk 37), checked against a WiiM Amp and an Audio Pro A10
MkII WiiM Edition (firmware 5.2). The app is native Java/Kotlin (4 DEX files, 24,548 classes,
no Flutter or React Native). Class names are R8-obfuscated (`defpackage.*`), but many packages and
some inner classes keep their names.

Status legend: ✅ implemented · 🔜 planned (milestone) · ⏸ deferred

## Methodology

| Step | Tooling | Result |
|---|---|---|
| Package inventory | REA 6.7.0 `inspect_android_package` (jadx-headless-mcp 0.7.1, JDK 21) | XAPK SHA-256 `686ba431…5f5671`; base APK SHA-256 `2c6e78ac…`; 35 permissions, 24,548 classes, 6,127 resources. Evidence `ev_9586957bcc765872f15ecda6eb5988bfe7a2aa16fe6581e7f011dda9109e1c97` |
| Class inventory | REA `search_android_classes` | Evidence `ev_79afed9b79514f5ed0483ae3aa05dd2d4462eb867e770de514d8f11f92bf82d1` |
| Bulk decompile | The JADX engine bundled in the same JAR, filtered to `com.wifiaudio.*`, `com.linkplay.*` and `defpackage.*` | 12,024 Java files, 95 methods failed to decompile. Used for searching; not retained as evidence |
| Key claims | REA `inspect_android_method` on the methods below | Evidence IDs in the next table |
| Packaged config | `assets/device_settings_config.json`, `assets/device_config_info.json` | Bundled in `crates/wiim-proto/data/` |
| Live checks | `wiim raw`/`wiim-cli` against both devices; state-changing tests restored the original state | Marked "verified live" below |

REA method evidence for the main protocol claims:

| Claim | Class.method | Evidence |
|---|---|---|
| URL scheme and port selection | `defpackage.gt2.d` | `ev_dcfa42a121f8fb3f0afc72a31202c383c16abfc179348470c6bab1444e64beaf` |
| Mutual TLS with a PKCS12 client cert, OkHttp timeouts | `defpackage.ob1.<init>` | `ev_e38b558092d8ce7e9136dc6337615b50893e7387d2946a3b5786ce01d0b45f2f` |
| PEQ filter-type table (AutoEQ tokens ↔ `LS/PK/HS/LP/HP`) | `defpackage.yq4.<clinit>` (REA returned smali) | `ev_b69fa8d523d2d1afe6d638609871f4cb5166cf0a4bd43a26bbb66dd9120f39bd` |
| PEQ editor limits | `defpackage.m31.c` | `ev_64e24853866af734340647ab5f541bde75b3bf76008d5ed1fa7cae8fb13e3366` |
| Status LED commands | `defpackage.f10.c` | `ev_dbf6e3f926adb2a75c901f35eb21926293c391e7da49393179437626b64b2223` |
| Output switch body | `…soundcard.AudioOutputSoundCardMode.toBody` | `ev_4f399f9a253183e8f06cc3dbf19abeb0e45af0c3909acd5b9dfe8d4994d11c54` |
| Multiroom join by IP and UUID | `com.wifiaudio.integration.multiroom.LPMultiroomManager.deviceJoinGroup` | `ev_2838fa3e8c68d0de45cf34558fd4f5dfeda41a6f0a88b96264de47b2a83ce056` |
| Alarm XML | `com.linkplay.lpmdpkit.bean.LPAlarmList.getAlarmXml` | `ev_f8403ae52c1e386277dd179aa98f66038044874359f69102738d91d9e9df86a0` |
| Preset key-mapping XML | `defpackage.rk2.k0` | `ev_1ef5d8924ca78bcd273c783aaaa1fe2a11a73cad1ea4ebf1095df025ae0ef0d9` |

Limitations:
- This is static analysis. The APK was never run, so call sites found here do not prove that a code path runs on a given model.
- Obfuscated names (`gt2`, `f10`, …) are specific to this build.
- The integer values of the PEQ mode map (`-1 OFF, 0 LS, 1 PK, 2 HS, 3 LP, 5 HP`) come from the JADX Java output of `yq4`. REA's smali view of the same initializer confirms the token pairs but does not make the integer pairing easy to read.
- The client certificate and its password live in the native library `libWiimuNDK`. They were deliberately **not** extracted. wiim-rs works without them on the tested devices.

## How the app talks to devices

| Layer | Mechanism | wiim-rs |
|---|---|---|
| Discovery | SSDP `M-SEARCH` to `239.255.255.250` (Cling stack). mDNS `_linkplay._tcp` (also browses `_airplay`, `_googlecast`, `_spotify-connect`, `_tidalconnect`, `_alexa`). IP cache and subnet-scan fallback | ✅ SSDP and mDNS, confirmed via `getStatusEx`, deduped by UUID; ✅ manual IP |
| Control | `GET <scheme>://<ip>[:4443]/httpapi.asp?command=<cmd>`. **Scheme selection (`gt2.d`):** the `security` field from `getStatusEx` set to `http` means plain HTTP; anything else (e.g. `https/2.0`) means HTTPS. Port 4443 is used when `getStatusEx` contains `gc4aVer`. **TLS (`ob1`):** OkHttp with a PKCS12 client certificate (`certificate_new` for "https 2.0", `certificate_old` for "https 3.0"; the password comes from the native lib), trust-all, and timeouts of 15 s connect, 30 s read, 10 s write. Replies are JSON, `OK`/`Failed`, or `{"status":"Failed"}` | ✅ `wiim-proto` probes 443, then 4443, then 80, and remembers what worked. No client cert is needed on the tested devices (both report `security: https/2.0`). JSON failures are detected |
| Playback and queue | UPnP SOAP at `:49152/description.xml` (the app rewrites 59152 to 49152): AVTransport, RenderingControl, ConnectionManager, the vendor service `urn:schemas-wiimu-com:service:PlayQueue:1`, and Tencent QPlay | ✅ description and SOAP client (`wiim-upnp`); ✅ PlayQueue current queue (M6); 🔜 GENA events |
| Feature discovery | `getStatusEx` version fields gate features: `deviceSettingVer` (≥1.0: ask the device with `getFeatureCapbility`), `audioInputModeVer` and `audioOutputModeVer` (1.0/1.1/1.3), `gc4aVer`. `GetAcousticCapability` gates the sound features. One raw bitmask check (`cap1 & 0x20000`); `plm_support`, `capability` and `streams` are parsed but rarely read | ✅ bundled per-project table, `getAudioInput/OutputCapbility`; 🔜 merge `getFeatureCapbility` and `GetAcousticCapability` into gating (M7) |
| Device setup | BLE provisioning (`com.lp.ble`, FastBLE, service `0000A501-…`), soft-AP "easylink" and WPS; `wlanConnectApEx[AES]:`, `setNetworkExAES:` | ⏸ M10 |
| Cloud | `cloud-api.linkplay.com/prod/ota/{check?fwUid=&mcuName=,betaList,joinBeta,removeBeta,getReleaseNote}`, `/prod/radio/list`, `cloud-api.wiimhome.com/prod/radio/station/list`, `api.linkplay.com/apiv1/muzo/forceupdate`, `autoeq.wiimhome.com`, warranty, analytics | 🔜 OTA (M8), radio (M6); ⏸ the rest |

### Device-reported capabilities (verified live, read-only)

`getFeatureCapbility` returns `{"ver":"1.0","feature":[{"name":…}]}`:

| Device | Features |
|---|---|
| WiiM Amp | `VOLUME_LIMIT`, `AUDIO_CHANNEL`, `VOLUME_BALANCE`, `FADE_EFFECTS`, `STATUS_LIGHT`, `VOLUME_INDICATOR`, `BUTTON_VOLUME_STEP`, `CEC_VOLUME_STEP` |
| Audio Pro A10 MkII | `VOLUME_LIMIT`, `FADE_EFFECTS`, `STATUS_LIGHT` |

The app also knows `FEATURE_FIXED_VOLUME`, `FEATURE_LINE_OUT_LEVEL`, `FEATURE_OVERRIDE_VOLUME_BUTTONS`
and `FEATURE_TOUCH_CONTROLS`. Note that the device reports `STATUS_LIGHT` on the A10, while the
bundled table marks the status light unsupported there. The device's own list should win.

`GetAcousticCapability` returns the same on both devices, except that MainProtect appears only on the Amp:
- GEQ.
- PEQ with filters `[OFF, LS, PK, HS, LP, HP]`.
- RC (room correction) with LevelMatch.
- EQHeadroom with modes Off/Auto/Manual.
- SubLPF.
- MainProtect (Amp only).
- Evaluation 1.1.
- EQBlock with blocks EQ and RC.
- OutputDelay from -1,000,000 to 1,000,000 µs in steps of 100.

There is no Loudness, DynamicBass, SoundMode or VoiceLevel entry. That is why those getters fail on
these models. The app shows those controls only when the capability is present.

### Multiroom notes (wmrm 4.3, firmware 5.2)
- Groups run over the LAN. A member keeps its own IP (`apcli0`). `getStatusEx` on a member reports
  `group: "1"`, `master_uuid` and `master_ip`.
- **Joining.** The app's current join command is `multiroom:JoinGroup:IP=<leaderIP>:uuid=<leaderUUID>`, sent to the member (`LPMultiroomManager.deviceJoinGroup`).
  - The leader must not itself be a member (`group == 0`).
  - The older `ConnectMasterAp:ssid=…:ch=…:auth=…:chext=0:JoinGroupMaster:eth<ip>…` form is the fallback. wiim-rs uses the router-mode `ConnectMasterAp` form, which is verified live.
  - Leaving is `multiroom:LeaveGroup` on the member.
- In `getSlaveList` the member `type` is the hardware platform (e.g. `WiiMu-AmlogicA1`), not the project.
- After leaving a group, a member can keep reporting `mode: 99` until something new plays.
- Sync tuning:
  - `multiroom:ConfigSet:leadtime:<v>`.
  - `multiroom:set_source_cache_time:<v>` and `multiroom:get_source_cache_time`.
  - `multiroom:ConfigGet:realtime_cache_limit`.
  - Ping tests: `multiroom:GetNameGroupPingSuggestion`, `multiroom:NameGroupPingTest:<…>` and `multiroom:GetNameGroupPingTestResult`.
  - Per-device delay: `SetSyncPlayExtraDelay:<v>` and `GetSyncPlayExtraDelay`.

### Firmware quirks we hit
- `getPlayerStatus` Title/Artist/Album are **hex-encoded UTF-8**. Most numbers arrive as strings.
- Placeholders such as `Unknown`, `unknow` and `un_known` mean "no value".
- `getStatusEx.ssid` is the device's **own hotspot** name. The joined network is `essid` (hex-encoded).
- `getMetaInfo` returns `Failed` when nothing is loaded. `mode: -1` means idle.
- EQ writes reload the DSP. The device can refuse connections for a moment afterwards, so wiim-rs retries.
- Values are stored **unclamped**: the firmware accepts out-of-range EQ values, so clients must clamp.

## Feature inventory

Settings menus in the app are **data-driven**. Every entry in `device_settings_config.json` has a
`type`, a `group` and `supportProduct`/`unSupportProduct` lists keyed by the firmware `project`
(see `wiim_proto::Capabilities`). Newer firmware also reports features itself (see above).

| Area (app group) | Feature | Key commands / services | Status |
|---|---|---|---|
| Devices | List, discovery, device info, connection info | `getStatusEx` | ✅ |
| Devices | Rename | `setDeviceName:` (the client percent-escapes `#&%+`) | ✅ GUI and `wiim settings name`, verified live |
| Devices | Wi-Fi status / switch network, band, roaming, static IP, DNS, IPv6 | `wlanGetApListEx`, `wlanConnectApEx:`, `setWlanBandConfig:`, `setNetworkPreferDNS:`, `setIPV6Enable:` | 🔜 M8 |
| Devices | Standby timer | `getPowerModeTime` (seconds: idle/standby/sleep/poweroff). The app's "Standby" setting is **`idleInterval`**. Setter: `setPowerModeTime:{"idleInterval":"<seconds>" }` (sic, with the space). Choices: 30 s, 2, 5, 15 and 30 min, 1, 2 and 4 h, Never (`-1`) | ✅ edit in Settings, verified on the Amp (including `-1`) |
| Devices | Reboot, factory reset | `reboot`, `restoreToDefault` | ✅ behind a confirmation (never run live) |
| Devices | Clock / time zone | `timeSync:<yyyyMMddHHmmss>` (local time). With `tz_info_ver`: `setTimezoneEx:<offsetHours incl. DST>:<dstHours>:<IANA id>`. Otherwise `setTimezone:<rawOffsetHours>`. The app sends these automatically | 🔜 M7 |
| Now playing | Play/pause/next/prev, seek, volume, mute | `setPlayerCmd:{onepause,pause,resume,next,prev,seek:,vol:,mute:}` | ✅ |
| Now playing | Shuffle/repeat | `setPlayerCmd:loopmode:N` | ✅ |
| Now playing | Metadata, album art, stream format | `getPlayerStatus`, `getMetaInfo`, AVTransport `GetPositionInfo` | ✅ |
| Now playing | Input switching | `setPlayerCmd:switchmode:{wifi,bluetooth,line-in,line-in2,auxIn,optical,co-axial,HDMI,udisk,phono}`; per-model list from `getAudioInputCapbility` | ✅ (picker shows only the model's inputs) |
| Now playing | Sleep timer | `setShutdown:<seconds>`, `getShutdown` (remaining seconds, `0` = off) | ✅ verified live |
| Automation | Presets: play | `getPresetInfo`, `MCUKeyShortClick:N` | ✅ |
| Automation | Presets: edit | PlayQueue `GetKeyMapping` / `SetKeyMapping`. The app writes the **whole list** (`rk2.k0`): `<?xml version="1.0"?><KeyList><ListName>KeyMappingQueue</ListName><MaxNumber>33</MaxNumber><Key0/><Key1><Name>…</Name><Source>…</Source><PicUrl>…</PicUrl><ContentType>…</ContentType><Shuffle>…</Shuffle><Loop>…</Loop><RoutineId>…</RoutineId>…</Key1>…</KeyList>`. The queue itself is backed up with `BackUpQueue` | ✅ move and clear, verified live (A10). Saving what plays to a preset needs the music service's queue backup (`BackUpQueue`), so it stays in the app |
| Automation | Alarms | `getAlarmClock:<0-2>` reads the slots. The app edits them through UPnP `SetAlarmQueue` / `GetAlarmQueue` / `DeleteAlarmQueue` with an `<AlarmInfo>` document (`LPAlarmList.getAlarmXml`): `<Name>`, `<Time>`, `<Trigger>` (every day becomes every week when the repeat mask has a 0), `<DaysSpecial>` (repeat mask), `<Method>`, `<Context>`, optional `<Source>`/`<DeviceSource>`, `<Volume>`, `<Enable>0/1`, `<PlayTime>`, optional `<DisplayTime>`/`<AlarmAlias>` | ✅ list, add, edit, on/off, delete, verified live (WiiM Amp, A10). See below |
| Queue | View, edit and reorder the queue | PlayQueue `BrowseQueue`, `CreateQueue`, `ReplaceQueue`, `DeleteQueue`, `AppendTracksInQueue[Ex]`, `RemoveTracksInQueue`, `PlayQueueWithIndex`, `GetQueueIndex`, `SetQueueLoopMode`, `SetQueuePolicy`, `BackUpQueue`; queues are `<PlayList><ListName>…` XML | ✅ view and play-from-track verified live; remove and move from the APK, not yet on hardware. See below |
| Multiroom | Join, leave, ungroup, member list, member volume | `ConnectMasterAp:JoinGroupMaster:eth<masterIP>:wifi0.0.0.0` (sent to the member), `multiroom:{getSlaveList,LeaveGroup,Ungroup,SlaveVolume:<ip>:<v>}`; newer `multiroom:JoinGroup:IP=…:uuid=…` | ✅ verified live |
| Multiroom | Member mute, channel, kick, group volume | `multiroom:{SlaveMute:<ip>:<0/1>,SlaveChannel:<ip>:<0/1/2>,SlaveKickout:<ip>}`, `setPlayerCmd:slave_vol:<v>` | ✅ channel and kick verified live (A10 leading a WiiM Amp); mute untested. `slave_vol` changed **only the leader's** volume in that test, so the GUI's group volume sets the leader (`setPlayerCmd:vol:`) and each member (`SlaveVolume`) instead |
| Multiroom | Saved ("persistent") groups: list, activate | `multiroom:getnamegrouplist` ✅ verified, `multiroom:setcurrentnamegroup:<id>` | ✅ list · activate untested |
| Multiroom | Save/edit named groups, ping test | `multiroom:savenamegrouplist:`, ping-test commands above | 🔜 (save payload not yet traced) |
| Sound | Group audio delay / sync | `GetSyncPlayExtraDelay` ✅ (read), `SetSyncPlayExtraDelay:<v>`, `multiroom:ConfigSet:leadtime:<v>`, source cache time | 🔜 set |
| Sound | Stereo pair | member channel via `SlaveChannel` ✅; the leader's own channel and the pairing wizard are 🔜 | partial |
| Sound | EQ per source: on/off, active plugin, presets | Each input keeps its own EQ state for each DSP plugin (`caps/Eq10HP` graphic, `caps/EqNp` parametric). JSON bodies: `EQGetLV2SourceBandEx:{"source_name","pluginURI"}`, `EQChangeSourceFX:{…}` (turns EQ on and makes the plugin active), `EQSourceOff:{…}`, `EQv2SourceLoad:{…,"Name"}` (returns the new state), `EQv2GetNewList:{"pluginURI"}` (`preset`/`custom`). Legacy `EQGetList`/`EQGetBand` (0–100 scale) still answer | ✅ verified live |
| Sound | Graphic 10-band and parametric 12-band EQ, save/rename/delete, import/export | `EQSetLV2SourceBand:{"pluginURI","source_name","EQBand":[{"param_name","value"}],"channelMode"}` (turns EQ on). Graphic params `band31hz`…`band16khz` in dB. Parametric bands `a`…`l`, each with `mode`, `freq`, `q` (classic Q) and `gain`. Modes: -1 off, 0 low shelf, 1 peak, 2 high shelf, **3 low-pass, 5 high-pass** (LP/HP have no gain). App limits: frequency 10–22,000 Hz (step 1), Q 0.1–24 (step 0.1), gain ±12 dB (step 0.1). `EQSourceSave:{…,"Name"}`, `EQv2Rename:{"pluginURI","Name","newName"}`, `EQv2Delete:{"pluginURI","Name"}`. AutoEQ import tokens `lowshelf12/peaking12/highshelf12/lowpass12/highpass12/noop` | ✅ GUI EQ tab with response graph (all six modes); import/export as wiim-rs JSON or AutoEQ `ParametricEQ.txt`; rename in the CLI. 🔜 L/R channel mode (`EQBandL`/`EQBandR`) |
| Sound | Balance | `setChannelBalance:<-1.0…1.0>` / `getChannelBalance` | ✅ verified live |
| Sound | Bass/treble, loudness, dynamic bass | `EQSetLoudness:{"on":0/1}`, `EQGetLoudness:{}`, `EQGetDynamicBass`, `MCU+PAS+EQSet:bass:<nn>&` (speaker models), legacy `EQSet:Bass:`/`EQSet:Treble:`. Shown only when `GetAcousticCapability` lists them, which neither test device does | 🔜 M7 (needs a device that has them) |
| Sound | EQ headroom, output delay, room correction level match | `GetAcousticCapability` → EQHeadroom (Off/Auto/Manual), OutputDelay (µs), RC.LevelMatch | 🔜 M7 (setters not yet traced) |
| Sound | Audio output mode | `getAudioOutputCapbility`, `getActiveSoundCardOutputMode`, `getSoundCardModeSupportList`. **New switch (`audioOutputModeVer` ≥ 1.1):** `setSoundCardOutputMode:{"index","mode","cardId","devName","devNameHex"}`, built from an entry of the support list. **Old switch:** `setAudioOutputHardwareMode:<n>` (WiiM non-Mini) or `GNOTIFY=KeyEvent:…`. Mode names: `AUDIO_OUTPUT_{SPDIF,AUX,COAX,LINEOUT,PHONE_JACK,SPEAKER,HDMI,ARC,BT_SOURCE,UAC_CARD,AIRPLAY_CAST,DLNA_CAST}_MODE`. The body is `{"index":1,"mode":"…","cardId":"hw:0,1","devName":"Speaker Out","devNameHex":"<upper-case hex of devName>"}`, in that key order. In the app's output list, `BT_SOURCE` opens Bluetooth pairing, and the Cast modes open their own screens; only sound cards switch with this command. On the Amp (fw 5.2), the support list holds just "Speaker Out" (a USB DAC adds one when plugged in). Re-selecting it answered `OK` with no change | ✅ switching between sound cards (shown when there are two or more) · ✅ Bluetooth output (see Bluetooth) |
| Sound | Output voltage, digital filter, multichannel | `getAudioOutputVrmsSupportList:{"ver":"1.1"}`, `getAudioOutputVrms:<mode>`, `setAudioOutputVrms:{"mode":…,"type":…}` (old: `getOutputVoltage`, `setOutputVoltage:<n>`, `getAuxVoltageSupportList`); `setOutputDigitalFilterType:`; `setDigitalAudioMultiChnlOutput:1` | 🔜 M7 |
| Sound | Max volume | `setMaxVolume:` (the current value is `max_volume` in `getStatusEx`) | ✅ |
| Sound | Audio input enable/auto-sense/passthrough, phono gain, CEC | `getAudioInputCapbility`, `getAudioInputEnable`, `getInputModeSupportList`, `setAudioInputEnable:`, `setHDMIAutoSenseEnable:`, `setSpdifAutoSenseEnable:`, `setAudioInputPassThroughEnable:`, `setPhonoGain:`, `setCecPowerCtrl:`; gated by `audioInputModeVer` | ✅ inputs listed · 🔜 enable/auto-sense (M7) |
| Sound | Room correction (RoomFit) | sweep `room_correction_sweep_3.wav`, target CSVs, `RoomCorrSet:`, `RoomCorrSetMode:`, `EQSetRCSubCal:`, `autoeq.wiimhome.com` | ⏸ M9 |
| Subwoofer | Wired sub LPF, delay, bypass, main-speaker protection | `setMRMSubLPF:`, `sub_delay:`, `setMainProtect:` (gated by SubLPF / MainProtect capabilities) | 🔜 M7 |
| Subwoofer | Wireless Sub Pro pairing | `multiroom:subwooferPair:`, `subwooferGetPairInfo`, `subwooferForget:` | 🔜 M7 |
| Home theater | Center, surround and height setup (Bar, Ultra, Amp Pro/Ultra, Ultimate) | MRM channel assignment | 🔜 M7 |
| Bluetooth | Sink/source pairing, history, latency. **Bluetooth output (app flow):** `startbtdiscovery:3`, then poll `getbtdiscoveryresult` until `scan_status` is 4; the list is in `list[]` with `name`, `ad` (address), `ct` (1 = connected) and `role`, and the app keeps `role` "Audio Sink". Connect with `connectbta2dpsynk:<ad>` and disconnect with `disconnectbta2dpsynk:<ad>` (`btdisconnectall` for the phone-input role `dpsource`); forget with `delbthistory:<ad>`. On the Amp, a scan ran (`scan_status` 1, then 4) and found no devices in pairing mode, so connecting is not verified yet. Bluetooth headphones are an *audio output* in the app (`AudioOutputListView`, mode `BT_SOURCE`), so pairing comes with output switching. Read-only on the Amp: `getbtstatus` → `{"status":6,"server":68,"a2dp_sink":{"pairing":0,"link_state":"disconnected","name":""}}`, `getbthistory` / `getbtdiscoveryresult` → `{"num":0,"scan_status":0}`, `get_bt_latency` → `80` | `startbtdiscovery:<sec>`, `getbtdiscoveryresult`, `clearbtdiscoveryresult`, `connectbta2dpsynk:<mac>`, `disconnectbta2dpsynk:<mac>`, `connectbta2dpsource:<mac>`, `getbthistory`, `delbthistory:<mac>`, `getbtpairstatus`, `getbtstatus`, `startbtserver`/`stopbtserver:<n>`, `set_bt_latency:` | ✅ Bluetooth output: scan, connect, disconnect, forget (Settings → Audio output) · connect not yet verified on hardware · 🔜 latency |
| Hardware | Status LED | `LED_SWITCH_STATUS_GET` → `{"current":N}` (newer; unknown on fw 5.2), fallback `LED_SWITCH_GET` (`1` on both devices); set with `LED_SWITCH_SET:<0/1>`. The WiiM Bar uses `setLightOperationBrightConfig:` | ✅ toggle in Settings, verified on the Amp |
| Hardware | Volume indicator light | `VOL_LED_SWITCH_GET` (`1` on the Amp), `VOL_LED_SWITCH_SET:<0/1>` | ✅ toggle in Settings (models with `volumeLight`) |
| Hardware | 12V trigger, volume steps (knob/remote/CEC), prompt sounds, touch controls | `set_{button,remote,cec}_volume_step:N` / `get_…_volume_step` (`{"status":"OK","button_volume_step":2}`), `disableLowPriorityPrompt:0/1` / `getLowPriorityPromptDisable`, `setTriggeroutStatus:<0/1>`: a one-shot "Trigger on / off once" (`FragTriggerOut`). The app refuses "off" while the device plays. Status comes from `getTriggeroutStatus` (`{"status":0/1}`) and the reboot option from `triggerOnByRebootGet`. Both answer `{"status":"Failed"}` on the Amp (fw 5.2), and the app then hides them | ✅ volume steps, voice prompts, 12V trigger on/off (Audio output; not fired in tests, because it switches the attached amplifier) · 🔜 touch (M7) |
| Hardware | Screen settings (Ultra/Bar): UI config, VU meter, wallpaper | `GetUIConfig`/`SetUIConfig`, `GetVUMeterMode`/`SetVUMeterMode`, `set_ui_wallpaper_list:` | 🔜 M7 |
| Voice / streaming | Chromecast, AirPlay password, Spotify Connect, Squeezelite/LMS (`getLMPFilterCapability`), Roon Ready, TIDAL Connect, HiPlay, TME Connect | `Cast:GetRegisterStatus` (`{"status":"ok","cast_registed":0}`), `Cast:Register` (accepts Google's Cast terms), `Cast:Deregister`, `Cast:EnableCast` / `Cast:Disable`, `Cast:{Enable,Disable}UsageReport`. `Squeezelite:getState` (`default_server`, `state`, `discover_list`, `connected_server`, `auto_connect`, …), `Squeezelite:discover`, `Squeezelite:connectServer:`, `Squeezelite:autoConnectEnable:`. `SetStreamServicesCapability:Active:Roon` | 🔜 M7 |
| Voice / streaming | AudioCast to other speakers | `audio_cast:*` (`audiocast` field in `getStatusEx`) | 🔜 M7 |
| Automation | Routines | `getRoutineCapability` (1.3 on the Amp) | ⏸ |
| Voice / streaming | Alexa (LWA login) | `alexa*`, `setAmazonAccessToken:` | ⏸ M10 |
| Remote | WiiM Voice Remote pairing and auto-OTA | `blehidpair:`, `setMVRemoteAutoEnable:`, `getMvRemoteUpdate{Start,StartCheck,DeviceOtaInfo}` | ⏸ M10 |
| Firmware | OTA check/update, beta, release notes | Cloud `prod/ota/check?fwUid=…&mcuName=…`, `betaList`/`joinBeta`/`removeBeta`, `getReleaseNote`; device `NotifyUpgradeType:firmware`, `getMvRomBurnPrecent`; logs `getsyslog` | 🔜 M8 |
| Browse | DLNA/UPnP media servers, NAS/SMB, local music | ContentDirectory `Browse`/`Search`, jcifs/smbj. A folder is played with PlayQueue `CreateQueue` (see below). SMB: the app lists shares itself (smbj/jcifs) and queues `smb://user:password@host/share/path` URLs with source `Samba`, when the device reports Samba support | ✅ media servers: browse and play a folder (Library tab), verified live · 🔜 NAS/SMB (needs an SMB client and a share to test), search |
| Browse | Internet radio (TuneIn, WiiM Radio, iHeart, Calm Radio) | `cloud-api.wiimhome.com/prod/radio/station/list`, `api.radiotime.com` (TuneIn, partner key). A station plays as a one-track `CustomRadio` queue (see below) | ✅ Radio in the Library tab: stations from radio-browser.info (no key), verified live · ⏸ TuneIn / WiiM Radio catalogues (vendor keys) |
| Browse | TIDAL, Qobuz, Amazon Music, Deezer, Spotify, Pandora, SoundCloud, Plex, YouTube, KKBox, QQ/Kugou, Presto, Nugs, … | `com.linkplay.lpms*` modules; need partner OAuth | ⏸ M10 |
| Account / app | WiiM account, extended warranty, support tickets, shop, analytics | — | ⏸ out of scope |

## Supported products
`device_config_info.json` maps firmware `project` and `pid` values to marketing names and images.
It covers WiiM Mini/Pro/Pro Plus/Ultra/Amp/Amp Pro/Amp Ultra/Sound/Sound Lite/Bar/Sub Pro/
VibeLink/CI modules, Audio Pro "W"/WiiM editions, and some third-party LinkPlay OEM products.

## Play queue (UPnP PlayQueue)

Traced in `CurrPlayListActivity` and its PlayQueue callbacks (classes `zc`, `l40`, `a51`, `nv4`, `il0`
in 3.6.14). The app always works on the queue named `CurrentQueue`. Indices are 1-based.

| Action | Arguments | Notes |
|---|---|---|
| `BrowseQueueEx` | `QueueName=CurrentQueue`, `TrackIndex=-1`, `TrackNums=50` | Used when the device's services capability is ≥ 1.6; else `BrowseQueue(QueueName=CurrentQueue)`. The page's `<ListInfo>` carries `<Offset>` (first index) and `<Limit>`. Verified live. For a stored queue name the paging arguments are ignored and the whole queue comes back |
| `PlayQueueWithIndex` | `QueueName=CurrentQueue`, `Index` | Verified live (WiiM Amp). Also starts a stored queue by its full name |
| `RemoveTracksInQueue` | `QueueName=CurrentQueue`, `Action=remove`, `RangStart`, `RangEnd` | The app removes one track (start = end) |
| `MoveTracksInQueue` | `QueueName=CurrentQueue`, `IndexList=<from>`, `ToIndex=<to>` | Only when the queue reports `<QueueVersion>`; older queues are reordered by `RemoveTracksInQueue(Action=move)` plus `AppendTracksInQueueEx` |
| `GetQueueIndex` | `QueueName=CurrentQueue` | `CurrentIndex`, `PreloadingIndex`, `CurrentPage`, `TrackNums`. `LastPlayIndex` in the browse answer gives the same index |

- **No current queue.** With nothing queued, every `CurrentQueue` call fails with UPnP error 501
  (`GeneratePlayListInQueueToXMLString failed`, `GetLastIndexByQueue failed`).
- **Track entries.** Each `<TrackN>` holds `<URL>`, `<Id>`, `<Source>` and usually a DIDL-Lite
  `<Metadata>` string. The track length is the `duration` attribute of `<res>`.
- **Radio.** A radio station is a one-track queue. The app shows no queue list for it.

## Preset keys (UPnP PlayQueue)

- **Read.** `GetKeyMapping` returns `<KeyList><ListName>KeyMappingQueue</ListName><MaxNumber>33</MaxNumber><Key0/><Key1>…</Key1>…</KeyList>`.
  Firmware returns all 33 keys.
- **What a key holds.** Key N is preset N. It holds:
  - `<Name>`: a stored queue, with the `_#~<date>` suffix.
  - `<Source>`, `<PicUrl>`, `<ContentType>`, `<RoutineId>`, `<Shuffle>` and `<Loop>`.
  - For radio, its own `<Url>` and `<Metadata>` (escaped DIDL).

  An empty key holds `<RoutineId>Empty</RoutineId>` or nothing.
- **Write.** `SetKeyMapping(QueueContext=<the whole list>)`, built as the app does (`va3.r`):
  `<?xml version="1.0"?><KeyList><ListName>KeyMappingQueue</ListName><MaxNumber>33</MaxNumber><Key0></Key0><Key1>…</Key1>…</KeyList>`.
  The app's "save to preset" flow uses `va3.s`, which adds `<ActionFlag>1</ActionFlag>`, after
  backing up the music service's queue.
- **Verified live** (Audio Pro A10, 2026-12-07):
  - Swapping keys and clearing a key change `getPresetInfo` straight away.
  - Writing back an unchanged key body is byte-identical when read again.
- **Connections.** The device's UPnP server (port 49152) closes idle keep-alive connections
  without notice. A client that reuses one fails with "connection closed before message
  completed". `wiim-upnp` opens a new connection per request. With that, writes followed at once
  by reads work (verified for presets and alarms).

## Alarms (UPnP RenderingControl)

Traced in `FragAlarmSetting`, `LPAlarmList.getAlarmXml` and `AlarmInfo` (3.6.14).

| Action | Arguments | Notes |
|---|---|---|
| `GetAlarmQueue` | `AlarmName=TotalAlarmQueue` | `<TotalAlarmQueue><QueueNumber>n</QueueNumber><ItemN><AlarmInfo>…` |
| `SetAlarmQueue` | `AlarmContext=<AlarmInfo>…</AlarmInfo>` | Creates or replaces the alarm with that `<Name>` |
| `DeleteAlarmQueue` | `AlarmName=clock_N` | Answers 501 when there is no such alarm |

- **Writing an alarm.** The app writes `<AlarmInfo>` with these elements, in this order:
  `Name`, `Time`, `Trigger`, `DaysSpecial`, `Method`, `Context`, optional `Source` and
  `DeviceSource`, `Volume`, `Enable`, `PlayTime`, optional `DisplayTime` and `AlarmAlias`.
  The firmware adds `Snooze`, `FadeInTime`, `UnVisible` and `SnoozeCount`.
- **Names.** Alarms are named `clock_1`…`clock_4`, or up to `clock_32` on devices with "new
  Spotify alarms". `clock_N` is httpapi `getAlarmClock:N`.
- **Times.** `Time` is the next ring in **UTC** (`yyyy-MM-dd HH:mm:ss`). `DisplayTime` is the
  same moment in local time.
- **Repeat days.** `DaysSpecial` is seven `0`/`1` values joined by `:`, **Monday first**.
- **Trigger.** `Trigger` is `Once`, `EveryDay` or `EveryWeek`. The app sends `EveryWeek` when
  some days are off.
- **Method.**
  - `PlayQueue` plays the stored queue named in `Context`. A preset's `<Name>` is such a queue.
  - `ChangeMode` with `DeviceSource` `line-in` switches to line in.
  - The firmware also knows `PlayKeyMap`, `PlayUrl`, `RunScript` and `Stop`.
- **Play time and volume.** `PlayTime` is in seconds (0 = until stopped). `Volume` is 0–100.
- **Verified live (2026-12-07).**
  - A one-time `PlayQueue` alarm on a WiiM Amp rang at the local minute it was set for.
  - It played the preset's station at the alarm's volume, and stopped after `PlayTime`.
  - Afterwards the firmware set it to `Enable 0`.
  - Turning alarms on and off, and deleting them, was verified on an A10.

## Media servers (UPnP ContentDirectory + PlayQueue `CreateQueue`)

Traced in `NasServer`, `qe3.c`, `jm3.a` / `jm3.i`, `p2.B` and `fk6` (3.6.14). The queues the app
leaves on a device (`BrowseQueue`) have the same layout.

- **Finding servers.** Use SSDP `ST: urn:schemas-upnp-org:device:MediaServer:1` and keep the
  servers whose description offers `ContentDirectory:1`. A WiiM with a USB drive runs its own
  server: "<room>:USB Disk", port 8200, MiniDLNA-based.
- **Browsing.** Call `Browse(ObjectID, BrowseFlag=BrowseDirectChildren, Filter=*, StartingIndex,
  RequestedCount, SortCriteria=)`. `Result` is DIDL-Lite: `<container id childCount>` for
  folders, `<item>` with `<res protocolInfo duration>` for tracks. `TotalMatches` gives the
  folder's size. The root is `0`.
- **Playing a folder.** PlayQueue `CreateQueue(QueueContext=<PlayList>)` with:
  ```
  <?xml version="1.0" ?><PlayList><ListName>{folder}</ListName><ListInfo>
    <SourceName>UPnPServer</SourceName><SearchUrl></SearchUrl><TrackNumber>n</TrackNumber>
    <TotalNumber>n</TotalNumber><PicUrl>…</PicUrl><StreamType>0</StreamType><StreamId>{folder id}</StreamId>
    <ShowName>{folder}</ShowName><PlayMedium>SONGLIST-LOCAL</PlayMedium><Quality>0</Quality>
    <StartPlayIndex>k</StartPlayIndex></ListInfo>
  <Tracks><Track1><Source>UPnPServer</Source><Id>{item id}</Id><URL>{res}</URL>
    <Metadata>{escaped DIDL-Lite}</Metadata></Track1>…</Tracks></PlayList>
  ```
  - Each track's metadata is the app's DIDL template: `<item id="{folder id}">`, `song:id`,
    `res duration="HH:MM:SS"`, `dc:title`, `upnp:artist`, `upnp:album`, `upnp:albumArtURI`.
  - The app splits lists longer than 500 tracks (`AppendTracksInQueueEx`). wiim-rs sends at
    most 500.
- **Start.** With PlayQueue service 1.2 and later, the device starts at `StartPlayIndex` by
  itself. The app calls `PlayQueueWithIndex` afterwards only for older service versions.
- **Verified live (2026-12-07).**
  - On a WiiM Amp, a 32-track USB album started at track 3 from `CreateQueue` alone.
  - The new current queue reports source `UPnPServer` and `QueueVersion`, so it can be
    reordered.
  - The stored queues (`TotalQueue`) were unchanged.
- **Other PlayQueue actions** in the device's SCPD: `DeleteQueue`, `BackUpQueue`,
  `ReplaceQueue`, `AppendQueue`, `SearchQueueOnline` and `SetQueuePolicy`.

## Internet radio (`CustomRadio` queue)

- **Format.** A station the app plays by URL is stored on the device as a one-track queue,
  read back from a preset with `BrowseQueue`:
  - The header has `SourceName CustomRadio`, `Radio 1` and `ContentType radio`.
  - `Track1` carries the stream as both `URL` and `song:id`, and the station name as
    `dc:title`.
- **Playing.** wiim-rs sends that document to `CreateQueue`.
- **Verified live (2026-12-07, WiiM Amp).** The stream started immediately. The track title
  came from the stream's own metadata, and the stored queues were unchanged.
- **Station directory.**
  - The app's catalogues need vendor keys: TuneIn (`api.radiotime.com`, partner id), WiiM
    Radio (`cloud-api.wiimhome.com/prod/radio/station/list`), iHeart and Calm Radio.
  - wiim-rs uses radio-browser.info instead: public, no key, `https://all.api.radio-browser.info`.
    - `/json/stations/search?name=…&hidebroken=true&order=clickcount&reverse=true`.
    - `/json/stations/topclick/N`.
    - Use `url_resolved` (playlists already resolved). HLS stations are skipped.

