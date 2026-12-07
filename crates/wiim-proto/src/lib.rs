//! Client for the LinkPlay / WiiM device HTTP API.
//!
//! WiiM devices accept `GET https://<ip>/httpapi.asp?command=<cmd>` (self-signed TLS;
//! the WiiM Home app also uses port 4443 and the legacy plain-HTTP endpoint). Responses are
//! either JSON documents or plain tokens such as `OK`.
//!
//! The command vocabulary was recovered from the WiiM Home 3.6.14 Android app (see `docs/`).

pub mod bluetooth;
pub mod capability;
mod client;
pub mod command;
pub mod eq;
mod lenient;
pub mod settings;
pub mod types;

pub use capability::{Capabilities, ProductInfo, SettingType};
pub use client::{Client, Error};
pub use command::{Channel, Command, LoopMode, PlaySource};
pub use types::{
    DeviceStatus, MetaInfo, NameGroup, NameGroupList, PlaybackState, PlayerStatus, Preset,
    PresetList, Slave, SlaveList,
};
