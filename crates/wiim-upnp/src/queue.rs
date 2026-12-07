//! The vendor PlayQueue service: the queue the device is playing ("CurrentQueue").
//!
//! Formats follow the WiiM Home app (`CurrPlayListActivity` and its PlayQueue callbacks) and
//! were confirmed against hardware for reads:
//! - `BrowseQueueEx(QueueName=CurrentQueue, TrackIndex=-1, TrackNums=50)` returns a page of the
//!   current queue with `<Offset>`; older firmware only has `BrowseQueue(QueueName)`.
//! - Both answer with a `<PlayList>` document whose `<TrackN>` entries carry a URL, an Id, the
//!   source and, usually, a DIDL-Lite `<Metadata>` string.
//! - With no current queue the device answers with UPnP error 501.
//! - Track indices are 1-based throughout.

use crate::xml::walk;
use crate::{Didl, Error, PLAY_QUEUE, Renderer};
use std::time::Duration;

/// The name the device gives the queue it is playing.
pub const CURRENT_QUEUE: &str = "CurrentQueue";

/// How many tracks one `BrowseQueueEx` page asks for, as the app does.
pub const PAGE: u32 = 50;

/// A play queue.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queue {
    /// The stored name, such as `Night Drive_#~2025-05-11 10:16:00`.
    pub name: String,
    /// `SourceName`: `UPnPServer`, `CustomRadio`, …
    pub source: String,
    /// `QueueVersion`; when present the device supports `MoveTracksInQueue`.
    pub version: Option<String>,
    /// All tracks in the queue (`TrackNumber`), which may exceed `tracks.len()` when paged.
    pub total: u32,
    /// The 1-based index of the track playing or last played (`LastPlayIndex`).
    pub current: Option<u32>,
    pub tracks: Vec<QueueTrack>,
}

impl Queue {
    /// The name without the `_#~<date>` suffix the device appends.
    pub fn display_name(&self) -> &str {
        self.name.split("_#~").next().unwrap_or(&self.name)
    }

    /// Tracks can be moved (`MoveTracksInQueue`) and not only removed.
    pub fn can_move(&self) -> bool {
        self.version.as_deref().is_some_and(|v| !v.is_empty())
    }
}

/// One entry of a queue.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QueueTrack {
    /// 1-based position in the queue.
    pub index: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_art_uri: String,
    pub duration: Option<Duration>,
    pub url: String,
    pub id: String,
    pub source: String,
}

/// Parse a `<PlayList>` document (the `QueueContext` of `BrowseQueue[Ex]`).
pub fn parse_queue(doc: &str) -> Result<Queue, Error> {
    let mut q = Queue::default();
    let mut offset: Option<u32> = None;
    let mut track_number: Option<u32> = None;
    let mut total_number: Option<u32> = None;
    // (position within the document, track)
    let mut tracks: Vec<(u32, QueueTrack)> = Vec::new();
    let mut cur = QueueTrack::default();
    let mut metadata = String::new();
    let num = |s: &str| s.trim().parse::<u32>().ok();
    walk(doc, |path, text| {
        let names: Vec<&str> = path.iter().map(String::as_str).collect();
        match names.as_slice() {
            [.., "PlayList", "ListName"] => q.name = text.trim().into(),
            [.., "ListInfo", "SourceName"] => q.source = text.trim().into(),
            [.., "ListInfo", "QueueVersion"] => {
                q.version = Some(text.trim().to_string()).filter(|v| !v.is_empty())
            }
            [.., "ListInfo", "TrackNumber"] => track_number = num(text),
            [.., "ListInfo", "TotalNumber"] => total_number = num(text),
            [.., "ListInfo", "LastPlayIndex"] => q.current = num(text).filter(|&i| i > 0),
            [.., "ListInfo", "Offset"] => offset = num(text),
            [.., "Tracks", _, "URL"] => cur.url = text.trim().into(),
            [.., "Tracks", _, "Id"] if cur.id.is_empty() => cur.id = text.trim().into(),
            [.., "Tracks", _, "Source"] => cur.source = text.trim().into(),
            [.., "Tracks", _, "Metadata"] => metadata = text.to_string(),
            [.., "Tracks", t] => {
                let pos = t.strip_prefix("Track").and_then(num).unwrap_or(0);
                let mut track = std::mem::take(&mut cur);
                if let Some(item) = Didl::parse(&std::mem::take(&mut metadata))
                    .ok()
                    .and_then(|d| d.items.into_iter().next())
                {
                    track.title = item.title;
                    track.artist = item.artist;
                    track.album = item.album;
                    track.album_art_uri = item.album_art_uri;
                    track.duration = item.duration;
                }
                tracks.push((pos, track));
            }
            _ => {}
        }
    })?;
    // A page starts at `Offset` (1-based); a whole queue has no offset.
    let first = offset.unwrap_or(1).max(1);
    q.tracks = tracks
        .into_iter()
        .map(|(pos, mut t)| {
            t.index = first + pos.max(1) - 1;
            t
        })
        .collect();
    q.tracks.sort_by_key(|t| t.index);
    q.total = track_number
        .or(total_number)
        .unwrap_or(q.tracks.len() as u32);
    Ok(q)
}

impl Renderer {
    /// The queue the device is playing, or `None` when it has none (UPnP error 501).
    /// Reads the first page with `BrowseQueueEx`, falling back to `BrowseQueue`.
    pub async fn current_queue(&self) -> Result<Option<Queue>, Error> {
        let page = PAGE.to_string();
        let ex = self
            .call(
                PLAY_QUEUE,
                "BrowseQueueEx",
                &[
                    ("QueueName", CURRENT_QUEUE),
                    ("TrackIndex", "-1"),
                    ("TrackNums", &page),
                ],
            )
            .await;
        let r = match ex {
            Ok(r) => r,
            Err(e) if is_no_queue(&e) => return Ok(None),
            Err(_) => match self
                .call(PLAY_QUEUE, "BrowseQueue", &[("QueueName", CURRENT_QUEUE)])
                .await
            {
                Ok(r) => r,
                Err(e) if is_no_queue(&e) => return Ok(None),
                Err(e) => return Err(e),
            },
        };
        let Some(doc) = r.get("QueueContext").filter(|d| !d.trim().is_empty()) else {
            return Ok(None);
        };
        parse_queue(doc).map(Some)
    }

    /// Play the current queue from track `index` (1-based).
    pub async fn play_queue_index(&self, index: u32) -> Result<(), Error> {
        let i = index.max(1).to_string();
        self.call(
            PLAY_QUEUE,
            "PlayQueueWithIndex",
            &[("QueueName", CURRENT_QUEUE), ("Index", &i)],
        )
        .await
        .map(drop)
    }

    /// Remove track `index` (1-based) from the current queue.
    pub async fn remove_from_queue(&self, index: u32) -> Result<(), Error> {
        let i = index.max(1).to_string();
        self.call(
            PLAY_QUEUE,
            "RemoveTracksInQueue",
            &[
                ("QueueName", CURRENT_QUEUE),
                ("Action", "remove"),
                ("RangStart", &i),
                ("RangEnd", &i),
            ],
        )
        .await
        .map(drop)
    }

    /// Move track `from` to position `to` (both 1-based) in the current queue. Needs a queue
    /// with a `QueueVersion` ([`Queue::can_move`]).
    pub async fn move_in_queue(&self, from: u32, to: u32) -> Result<(), Error> {
        let (from, to) = (from.max(1).to_string(), to.max(1).to_string());
        self.call(
            PLAY_QUEUE,
            "MoveTracksInQueue",
            &[
                ("QueueName", CURRENT_QUEUE),
                ("IndexList", &from),
                ("ToIndex", &to),
            ],
        )
        .await
        .map(drop)
    }
}

/// The device's answer when nothing is queued: `501 GeneratePlayListInQueueToXMLString failed`.
fn is_no_queue(e: &Error) -> bool {
    matches!(e, Error::Fault { detail, .. } if detail.starts_with("501"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A paged `BrowseQueueEx` answer, shaped like the hardware's with made-up content.
    const PAGE_DOC: &str = r#"<?xml version="1.0"?>
<PlayList>
<ListName>Night Drive_#~2025-05-11 10:16:00</ListName>
<ListInfo>
<QueueVersion>2.0</QueueVersion>
<SourceName>UPnPServer</SourceName>
<TotalNumber>32</TotalNumber>
<TrackNumber>32</TrackNumber>
<LastPlayIndex>26</LastPlayIndex>
<Offset>25</Offset>
<Limit>50</Limit>
</ListInfo>
<Tracks>
<Track1>
<URL>http://127.0.0.1:8200/MediaItems/1.flac</URL>
<Metadata>&lt;?xml version=&quot;1.0&quot;?&gt;
&lt;DIDL-Lite xmlns:dc=&quot;http://purl.org/dc/elements/1.1/&quot; xmlns:upnp=&quot;urn:schemas-upnp-org:metadata-1-0/upnp/&quot; xmlns=&quot;urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/&quot;&gt;
&lt;upnp:class&gt;object.item.audioItem.musicTrack&lt;/upnp:class&gt;
&lt;item id=&quot;1$7$0&quot;&gt;
&lt;res protocolInfo=&quot;http-get:*:audio/flac:*&quot; duration=&quot;00:05:22&quot;&gt;http://127.0.0.1:8200/MediaItems/1.flac&lt;/res&gt;
&lt;dc:title&gt;Harbour Lights&lt;/dc:title&gt;
&lt;upnp:album&gt;Night Drive&lt;/upnp:album&gt;
&lt;upnp:artist&gt;The Example Band&lt;/upnp:artist&gt;
&lt;/item&gt;
&lt;/DIDL-Lite&gt;
</Metadata>
<Id>1$7$0$0</Id>
<Source>UPnPServer</Source>
<Id>1$7$0$0</Id>
</Track1>
<Track2>
<URL>http://127.0.0.1:8200/MediaItems/2.flac</URL>
<Metadata>&lt;DIDL-Lite xmlns:dc=&quot;http://purl.org/dc/elements/1.1/&quot;&gt;&lt;item&gt;&lt;dc:title&gt;Overpass&lt;/dc:title&gt;&lt;res duration=&quot;0&quot;&gt;&lt;/res&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</Metadata>
<Source>UPnPServer</Source>
</Track2>
<Track3>
<Id>https://radio.example/stream</Id>
<URL>https://radio.example/stream</URL>
<Source>CustomRadio</Source>
</Track3>
</Tracks>
</PlayList>"#;

    #[test]
    fn parses_a_page_of_the_current_queue() {
        let q = parse_queue(PAGE_DOC).unwrap();
        assert_eq!(q.display_name(), "Night Drive");
        assert_eq!(q.source, "UPnPServer");
        assert!(q.can_move());
        assert_eq!(q.total, 32);
        assert_eq!(q.current, Some(26));
        let idx: Vec<u32> = q.tracks.iter().map(|t| t.index).collect();
        assert_eq!(idx, [25, 26, 27]);
        let t = &q.tracks[0];
        assert_eq!(t.title, "Harbour Lights");
        assert_eq!(t.artist, "The Example Band");
        assert_eq!(t.album, "Night Drive");
        assert_eq!(t.duration, Some(Duration::from_secs(322)));
        assert_eq!(t.id, "1$7$0$0");
        // A zero duration means unknown.
        assert_eq!(q.tracks[1].title, "Overpass");
        assert_eq!(q.tracks[1].duration, None);
        // No metadata: only the URL is known.
        assert_eq!(q.tracks[2].title, "");
        assert_eq!(q.tracks[2].url, "https://radio.example/stream");
    }

    #[test]
    fn a_whole_queue_counts_from_one() {
        let doc = PAGE_DOC.replace("<Offset>25</Offset>", "");
        let q = parse_queue(&doc).unwrap();
        let idx: Vec<u32> = q.tracks.iter().map(|t| t.index).collect();
        assert_eq!(idx, [1, 2, 3]);
    }

    #[test]
    fn a_missing_queue_is_recognised() {
        let e = Error::Fault {
            action: "BrowseQueueEx".into(),
            detail: "501 GeneratePlayListInQueueToXMLString failed".into(),
        };
        assert!(is_no_queue(&e));
        let other = Error::Fault {
            action: "BrowseQueueEx".into(),
            detail: "401 Invalid Action".into(),
        };
        assert!(!is_no_queue(&other));
    }
}
