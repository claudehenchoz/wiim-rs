//! Bluetooth output in Settings: play the room through Bluetooth headphones or a speaker.
//! It follows the WiiM Home app: scan, list the devices that can play sound, connect;
//! disconnect or forget paired ones (see `wiim_proto::bluetooth`).

use crate::app::{App, Device, Message};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{HIT, SP4, SP8, SP12, SP16};
use crate::theme::{button as btn, text as tx, widget};
use iced::widget::{button, column, container, row};
use iced::{Alignment, Element, Length, Padding, Task};
use std::time::Duration;
use wiim_proto::Command;
use wiim_proto::bluetooth::{BtDevice, BtList};

/// Scan length in seconds, as the app.
const SCAN_SECS: u8 = 3;
/// Polls of the scan result, one a second.
const POLLS: u32 = 8;
/// Connecting takes a few seconds; read the state again after this.
const SETTLE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub enum BtMsg {
    Scan,
    /// Devices found, for the room with this id.
    Found(String, Result<BtList, String>),
    Connect(String),
    Disconnect(String),
    Forget(String),
    Done(String, Result<(), String>),
}

/// What the Bluetooth editor keeps between messages.
#[derive(Debug, Default)]
pub struct BtState {
    pub scanning: bool,
    /// Devices found by the last scan (sinks only).
    pub found: Option<Vec<BtDevice>>,
    /// The address being connected or disconnected.
    pub busy: Option<String>,
}

impl App {
    pub(crate) fn update_bluetooth(&mut self, msg: BtMsg) -> Task<Message> {
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let (id, client) = (d.id(), d.client.clone());
        match msg {
            BtMsg::Scan => {
                self.bt.scanning = true;
                self.bt.found = None;
                if self.demo {
                    self.bt.scanning = false;
                    self.bt.found = Some(crate::demo::bt_found());
                    return Task::none();
                }
                Task::perform(
                    async move {
                        client
                            .exec(&Command::BtStartScan(SCAN_SECS))
                            .await
                            .map_err(|e| e.to_string())?;
                        let mut last = BtList::default();
                        for _ in 0..POLLS {
                            tokio::time::sleep(Duration::from_secs(1)).await;
                            last = client.bt_scan_result().await.map_err(|e| e.to_string())?;
                            if last.scan_done() {
                                break;
                            }
                        }
                        Ok(last)
                    },
                    move |r| Message::Bluetooth(BtMsg::Found(id.clone(), r)),
                )
            }
            BtMsg::Found(for_id, result) => {
                if for_id != id {
                    return Task::none();
                }
                self.bt.scanning = false;
                match result {
                    Ok(list) => self.bt.found = Some(list.sinks().cloned().collect()),
                    Err(e) => {
                        self.bt.found = Some(Vec::new());
                        self.status_line =
                            Some(format!("Couldn't search for Bluetooth devices: {e}"));
                    }
                }
                Task::none()
            }
            BtMsg::Connect(addr) => self.bt_command(Command::BtConnectSink(addr.clone()), addr),
            BtMsg::Disconnect(addr) => {
                self.bt_command(Command::BtDisconnectSink(addr.clone()), addr)
            }
            BtMsg::Forget(addr) => self.bt_command(Command::BtForget(addr.clone()), addr),
            BtMsg::Done(id, result) => {
                self.bt.busy = None;
                if let Err(e) = result {
                    self.status_line = Some(format!("Bluetooth: {e}"));
                }
                // Read the status and paired list again.
                match self.devices.iter().find(|d| d.id() == id) {
                    Some(d) => crate::app::load_settings_task(id, d.client.clone()),
                    None => Task::none(),
                }
            }
        }
    }

    fn bt_command(&mut self, cmd: Command, addr: String) -> Task<Message> {
        let Some(d) = self.selected_device() else {
            return Task::none();
        };
        let (id, client) = (d.id(), d.client.clone());
        if self.demo {
            if let Some(d) = self.device_mut(&id) {
                crate::demo::apply(d, &cmd);
            }
            return Task::none();
        }
        self.bt.busy = Some(addr);
        Task::perform(
            async move {
                let r = client
                    .exec(&cmd)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string());
                tokio::time::sleep(SETTLE).await;
                r
            },
            move |r| Message::Bluetooth(BtMsg::Done(id.clone(), r)),
        )
    }
}

/// "Desk Headphones" while connected, else "Off".
pub fn summary(d: &Device) -> String {
    d.settings
        .as_ref()
        .and_then(|s| s.bt_history.as_ref())
        .and_then(|h| h.list.iter().find(|x| x.is_connected()))
        .map_or_else(|| "Off".into(), |x| x.name.clone())
}

/// The editor under the Bluetooth output row.
pub fn editor<'a>(app: &'a App, d: &'a Device) -> Element<'a, Message> {
    let bt = &app.bt;
    let paired: Vec<&BtDevice> = d
        .settings
        .as_ref()
        .and_then(|s| s.bt_history.as_ref())
        .map(|h| h.list.iter().filter(|x| x.is_sink()).collect())
        .unwrap_or_default();
    let busy = |a: &str| bt.busy.as_deref() == Some(a);
    let small = |i: Icon, m: Option<Message>| {
        button(container(icon::icon(i, icon::TINY)).center(Length::Fill))
            .width(HIT)
            .height(HIT)
            .padding(0)
            .style(btn::icon)
            .on_press_maybe(m)
    };
    let device_row = |x: &BtDevice, actions: Element<'a, Message>| -> Element<'a, Message> {
        let name = if x.name.is_empty() {
            x.address.clone()
        } else {
            x.name.clone()
        };
        let mut info = column![tx::body(name)];
        if x.is_connected() {
            info = info.push(tx::small("Playing through this device"));
        }
        row![info.width(Length::Fill), actions]
            .spacing(SP8)
            .align_y(Alignment::Center)
            .padding(Padding::from([SP4, 0.0]))
            .into()
    };

    let mut col = column![].spacing(SP12);
    if !paired.is_empty() {
        let mut list = column![tx::label("Paired")].spacing(SP4);
        for x in &paired {
            let a = x.address.clone();
            let main = if x.is_connected() {
                widget::action(
                    if busy(&a) {
                        "Disconnecting…"
                    } else {
                        "Disconnect"
                    },
                    btn::quiet,
                    (!busy(&a)).then(|| Message::Bluetooth(BtMsg::Disconnect(a.clone()))),
                )
            } else {
                widget::action(
                    if busy(&a) { "Connecting…" } else { "Connect" },
                    btn::quiet,
                    (bt.busy.is_none()).then(|| Message::Bluetooth(BtMsg::Connect(a.clone()))),
                )
            };
            let forget = small(
                Icon::Close,
                (!x.is_connected() && bt.busy.is_none())
                    .then(|| Message::Bluetooth(BtMsg::Forget(a.clone()))),
            );
            list = list.push(device_row(x, row![main, forget].spacing(SP4).into()));
        }
        col = col.push(list);
    }

    let found: Vec<&BtDevice> = bt
        .found
        .iter()
        .flatten()
        .filter(|f| !paired.iter().any(|p| p.address == f.address))
        .collect();
    let search = widget::action(
        if bt.scanning {
            "Searching…"
        } else {
            "Search for devices"
        },
        btn::secondary,
        (!bt.scanning && bt.busy.is_none()).then_some(Message::Bluetooth(BtMsg::Scan)),
    );
    col = col.push(row![search].align_y(Alignment::Center));
    match (&bt.found, found.is_empty()) {
        (Some(_), true) if !bt.scanning => {
            col = col.push(tx::small("No new devices found."));
        }
        (Some(_), false) => {
            let mut list = column![tx::label("Found")].spacing(SP4);
            for x in found {
                let a = x.address.clone();
                list = list.push(device_row(
                    x,
                    widget::action(
                        if busy(&a) { "Connecting…" } else { "Connect" },
                        btn::quiet,
                        (bt.busy.is_none()).then(|| Message::Bluetooth(BtMsg::Connect(a.clone()))),
                    )
                    .into(),
                ));
            }
            col = col.push(list);
        }
        _ => {}
    }
    let col = col
        .push(tx::small(
            "Put your headphones or speaker in pairing mode, then search. While connected, the room plays through it.",
        ))
        .spacing(SP16);
    container(col)
        .padding(Padding {
            top: SP8,
            ..Padding::ZERO
        })
        .into()
}
