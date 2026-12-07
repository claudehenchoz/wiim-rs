//! Up next: the queue the room is playing (UPnP PlayQueue `CurrentQueue`). Rows play from
//! that track; Edit shows move and remove buttons.

use crate::app::{App, Device, Message};
use crate::theme::icon::{self, Icon};
use crate::theme::tokens::{HIT, SP4, SP8, SP12, SP20, SP32, dim};
use crate::theme::{button as btn, container as cont, text as tx, widget};
use iced::widget::{Space, button, column, container, row};
use iced::{Alignment, Element, Length, Padding, Task};
use std::net::IpAddr;
use std::time::Duration;
use wiim_upnp::{Queue, Renderer};

/// The device needs a moment after a queue edit before it reports the new queue.
const SETTLE: Duration = Duration::from_millis(600);

/// Rows shown under the current track.
const ROWS: usize = 30;

#[derive(Debug, Clone)]
pub enum QueueMsg {
    /// The UPnP connection (kept for the next call) and the queue, or `None` with no queue.
    Loaded(String, Box<Option<Renderer>>, Result<Option<Queue>, String>),
    /// Play from track N (1-based).
    Play(u32),
    Remove(u32),
    /// Move track `from` to `to` (1-based).
    Move(u32, u32),
    ToggleEdit,
    Done(String, Result<(), String>),
}

/// What a queue edit does.
#[derive(Debug, Clone, Copy)]
enum Edit {
    Play(u32),
    Remove(u32),
    Move(u32, u32),
}

impl App {
    /// Read the room's current queue. Nothing happens in demo mode.
    pub(crate) fn load_queue(&self, id: &str, delay: Duration) -> Task<Message> {
        if self.demo {
            return Task::none();
        }
        let Some(d) = self.devices.iter().find(|d| d.id() == id) else {
            return Task::none();
        };
        let (ip, renderer, http, id) = (
            d.found.ip,
            d.renderer.clone(),
            wiim_upnp::default_http(),
            id.to_string(),
        );
        Task::perform(
            async move {
                tokio::time::sleep(delay).await;
                let r = match renderer {
                    Some(r) => r,
                    None => match Renderer::connect(http, &ip.to_string()).await {
                        Ok(r) => r,
                        Err(e) => return (None, Err(e.to_string())),
                    },
                };
                let q = r.current_queue().await.map_err(|e| e.to_string());
                (Some(r), q)
            },
            move |(r, q)| Message::Queue(QueueMsg::Loaded(id.clone(), Box::new(r), q)),
        )
    }

    pub(crate) fn update_queue(&mut self, msg: QueueMsg) -> Task<Message> {
        match msg {
            QueueMsg::Loaded(id, renderer, result) => {
                let Some(d) = self.device_mut(&id) else {
                    return Task::none();
                };
                if renderer.is_some() {
                    d.renderer = *renderer;
                }
                match result {
                    Ok(q) => d.queue = q,
                    // Keep what we had; the next track change tries again.
                    Err(e) => tracing::debug!("queue of {id}: {e}"),
                }
                Task::none()
            }
            QueueMsg::ToggleEdit => {
                self.queue_editing = !self.queue_editing;
                Task::none()
            }
            QueueMsg::Play(i) => self.edit_queue(Edit::Play(i)),
            QueueMsg::Remove(i) => self.edit_queue(Edit::Remove(i)),
            QueueMsg::Move(from, to) => self.edit_queue(Edit::Move(from, to)),
            QueueMsg::Done(id, result) => {
                if let Err(e) = result {
                    self.status_line = Some(e);
                }
                self.poll_in_flight = false;
                Task::batch([self.load_queue(&id, SETTLE), Task::done(Message::Tick)])
            }
        }
    }

    fn edit_queue(&mut self, edit: Edit) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        if self.demo {
            if let Some(q) = self.device_mut(&id).and_then(|d| d.queue.as_mut()) {
                apply(q, edit);
            }
            return Task::none();
        }
        let Some(d) = self.device_mut(&id) else {
            return Task::none();
        };
        // Show the edit straight away; the reload confirms it.
        if let Some(q) = d.queue.as_mut()
            && !matches!(edit, Edit::Play(_))
        {
            apply(q, edit);
        }
        let ip: IpAddr = d.found.ip;
        let renderer = d.renderer.clone();
        Task::perform(
            async move {
                let r = match renderer {
                    Some(r) => r,
                    None => Renderer::connect(wiim_upnp::default_http(), &ip.to_string())
                        .await
                        .map_err(|e| e.to_string())?,
                };
                match edit {
                    Edit::Play(i) => r.play_queue_index(i).await,
                    Edit::Remove(i) => r.remove_from_queue(i).await,
                    Edit::Move(from, to) => r.move_in_queue(from, to).await,
                }
                .map_err(|e| e.to_string())
            },
            move |r| Message::Queue(QueueMsg::Done(id.clone(), r)),
        )
    }
}

/// Apply an edit to a local copy of the queue (demo mode, and before the device confirms).
fn apply(q: &mut Queue, edit: Edit) {
    let pos = |q: &Queue, i: u32| q.tracks.iter().position(|t| t.index == i);
    match edit {
        Edit::Play(i) => q.current = Some(i),
        Edit::Remove(i) => {
            if let Some(p) = pos(q, i) {
                q.tracks.remove(p);
                for t in q.tracks.iter_mut().filter(|t| t.index > i) {
                    t.index -= 1;
                }
                q.total = q.total.saturating_sub(1);
                q.current = q.current.map(|c| if c > i { c - 1 } else { c });
            }
        }
        Edit::Move(from, to) => {
            if let (Some(a), Some(b)) = (pos(q, from), pos(q, to)) {
                let t = q.tracks.remove(a);
                q.tracks.insert(b, t);
                let first = q.tracks.first().map_or(1, |t| t.index.min(from).min(to));
                for (k, t) in q.tracks.iter_mut().enumerate() {
                    t.index = first + k as u32;
                }
                q.current = q.current.map(|c| match c {
                    c if c == from => to,
                    c if from < to && c > from && c <= to => c - 1,
                    c if to < from && c >= to && c < from => c + 1,
                    c => c,
                });
            }
        }
    }
}

/// "5:22", or "1:02:03".
fn duration(d: Duration) -> String {
    let secs = d.as_secs();
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// The track's title, or the last part of its URL when the queue has no metadata.
fn title(t: &wiim_upnp::QueueTrack) -> String {
    if !t.title.trim().is_empty() {
        return t.title.trim().to_string();
    }
    t.url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown track")
        .to_string()
}

/// Up next: the current track and what follows. Hidden without a queue of two or more tracks.
pub fn up_next<'a>(app: &'a App, d: &'a Device) -> Option<Element<'a, Message>> {
    let q = d.queue.as_ref()?;
    if q.total < 2 || q.tracks.is_empty() {
        return None;
    }
    // A follower plays its leader's queue; it can't change it.
    let live = !d.is_slave();
    let editing = app.queue_editing && live;
    let edit = button(container(tx::control(if editing { "Done" } else { "Edit" })).center_y(SP32))
        .padding(Padding::from([0.0, SP8]))
        .height(SP32)
        .style(btn::quiet)
        .on_press_maybe(live.then_some(Message::Queue(QueueMsg::ToggleEdit)));
    let header = container(
        row![tx::label("Up next"), Space::new().width(Length::Fill), edit]
            .align_y(Alignment::Center),
    )
    .padding(Padding {
        bottom: SP8,
        ..Padding::ZERO
    });

    let start = q
        .current
        .and_then(|c| q.tracks.iter().position(|t| t.index == c))
        .unwrap_or(0);
    let last = q.tracks.last().map_or(0, |t| t.index);
    let first = q.tracks.first().map_or(0, |t| t.index);
    let shown = q.tracks.iter().skip(start).take(ROWS);
    let rows = widget::separated(shown.map(|t| {
        let current = q.current == Some(t.index);
        let dot: Element<'_, Message> = if current {
            container(Space::new())
                .width(dim::QUEUE_DOT)
                .height(dim::QUEUE_DOT)
                .style(cont::queue_current)
                .into()
        } else {
            Space::new().width(dim::QUEUE_DOT).into()
        };
        let name = if current {
            tx::body_medium(title(t))
        } else {
            tx::body(title(t))
        };
        let mut info = column![name];
        if !t.artist.is_empty() {
            info = info.push(tx::small(t.artist.clone()));
        }
        let mut r = row![dot, info.width(Length::Fill)]
            .spacing(SP12)
            .align_y(Alignment::Center);
        if editing {
            let small = |i: Icon, m: Option<Message>| {
                button(container(icon::icon(i, icon::TINY)).center(Length::Fill))
                    .width(HIT)
                    .height(HIT)
                    .padding(0)
                    .style(btn::icon)
                    .on_press_maybe(m)
            };
            if q.can_move() {
                r = r.push(small(
                    Icon::ChevronUp,
                    (t.index > first)
                        .then_some(Message::Queue(QueueMsg::Move(t.index, t.index - 1))),
                ));
                r = r.push(small(
                    Icon::ChevronDown,
                    (t.index < last)
                        .then_some(Message::Queue(QueueMsg::Move(t.index, t.index + 1))),
                ));
            }
            r = r.push(small(
                Icon::Close,
                (!current).then_some(Message::Queue(QueueMsg::Remove(t.index))),
            ));
            container(r).padding(Padding::from([SP4, 0.0])).into()
        } else {
            if let Some(len) = t.duration {
                r = r.push(widget::number(tx::small(duration(len)), dim::QUEUE_TIME));
            }
            let r = r.padding(Padding::from([SP12 - SP4 / 2.0, 0.0]));
            // The playing track, and every row of a follower, is not a button.
            if current || !live {
                container(r).width(Length::Fill).into()
            } else {
                button(r)
                    .width(Length::Fill)
                    .padding(0)
                    .style(btn::list_row)
                    .on_press(Message::Queue(QueueMsg::Play(t.index)))
                    .into()
            }
        }
    }));

    let mut body = column![header, rows].spacing(SP4);
    let after = q
        .total
        .saturating_sub(q.tracks.get(start).map_or(0, |t| t.index) - 1);
    let hidden = after.saturating_sub(ROWS as u32);
    if hidden > 0 {
        body = body.push(
            container(tx::small(format!("{hidden} more in {}", q.display_name())))
                .padding(Padding::from([SP8, 0.0])),
        );
    }
    Some(
        container(body)
            .padding(SP20)
            .width(Length::Fill)
            .style(cont::panel)
            .into(),
    )
}
