//! UPnP / DLNA media servers: browse a ContentDirectory, and play a folder on a WiiM by handing
//! it a queue document (PlayQueue `CreateQueue`), the way the WiiM Home app does.
//!
//! The queue document's format comes from the app (`jm3.a` / `jm3.i`, 3.6.14) and matches the
//! queues the app leaves on the device (`BrowseQueue`): `<PlayList>` with a `<ListInfo>` header
//! (`SourceName` `UPnPServer`, `StartPlayIndex`) and one `<TrackN>` per track, each carrying its
//! URL and an escaped DIDL-Lite `<Metadata>` document.

use crate::xml::{escape, walk_attrs};
use crate::{DeviceDescription, Error, PLAY_QUEUE, Renderer, parse_hms};
use std::time::Duration;

pub const CONTENT_DIRECTORY: &str = "urn:schemas-upnp-org:service:ContentDirectory:1";
/// SSDP search target for media servers.
pub const MEDIA_SERVER: &str = "urn:schemas-upnp-org:device:MediaServer:1";
/// The source name the WiiM app gives media-server queues.
pub const UPNP_SOURCE: &str = "UPnPServer";
/// The root container of every ContentDirectory.
pub const ROOT: &str = "0";
/// How many tracks one queue document carries (the app appends past this; we stop).
pub const MAX_QUEUE: usize = 500;
/// Entries asked for per `Browse` call.
const PAGE: u32 = 200;

/// A media server on the network.
#[derive(Debug, Clone)]
pub struct MediaServer {
    http: reqwest::Client,
    pub description: DeviceDescription,
    control_url: String,
}

/// A folder or a track in a media server.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Folder(Folder),
    Track(MediaTrack),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folder {
    pub id: String,
    pub title: String,
    /// `childCount`, when the server gives it.
    pub children: Option<u32>,
    pub art: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaTrack {
    pub id: String,
    pub parent: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    pub url: String,
    pub duration: Option<Duration>,
}

/// One page of a folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub entries: Vec<Entry>,
    /// All entries in the folder (`TotalMatches`).
    pub total: u32,
}

impl Page {
    pub fn tracks(&self) -> impl Iterator<Item = &MediaTrack> {
        self.entries.iter().filter_map(|e| match e {
            Entry::Track(t) => Some(t),
            Entry::Folder(_) => None,
        })
    }
}

impl MediaServer {
    /// A media server from its description, if it has a ContentDirectory.
    pub fn from_description(http: reqwest::Client, description: DeviceDescription) -> Option<Self> {
        let service = description.service(CONTENT_DIRECTORY)?;
        let control_url = description.absolute(&service.control_url);
        Some(Self {
            http,
            description,
            control_url,
        })
    }

    /// Fetch the description at `location` (from SSDP).
    pub async fn connect(http: reqwest::Client, location: &str) -> Result<Self, Error> {
        let d = crate::fetch_description(&http, location).await?;
        Self::from_description(http, d)
            .ok_or_else(|| Error::MissingService(CONTENT_DIRECTORY.into()))
    }

    pub fn name(&self) -> &str {
        &self.description.friendly_name
    }

    /// Stable identity: the server's UDN.
    pub fn id(&self) -> &str {
        &self.description.udn
    }

    /// One page of folder `id`.
    pub async fn browse(&self, id: &str, start: u32, count: u32) -> Result<Page, Error> {
        let (start, count) = (start.to_string(), count.to_string());
        let args = [
            ("ObjectID", id),
            ("BrowseFlag", "BrowseDirectChildren"),
            ("Filter", "*"),
            ("StartingIndex", start.as_str()),
            ("RequestedCount", count.as_str()),
            ("SortCriteria", ""),
        ];
        let out = crate::soap(
            &self.http,
            &self.control_url,
            CONTENT_DIRECTORY,
            "Browse",
            &args,
        )
        .await?;
        let mut page = parse_browse(out.get("Result").map_or("", String::as_str))?;
        page.total = out
            .get("TotalMatches")
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(page.entries.len() as u32);
        Ok(page)
    }

    /// Folder `id`, up to `max` entries.
    pub async fn browse_all(&self, id: &str, max: usize) -> Result<Page, Error> {
        let mut page = self.browse(id, 0, PAGE).await?;
        while page.entries.len() < max && (page.entries.len() as u32) < page.total {
            let more = self.browse(id, page.entries.len() as u32, PAGE).await?;
            if more.entries.is_empty() {
                break;
            }
            page.entries.extend(more.entries);
        }
        page.entries.truncate(max);
        Ok(page)
    }
}

/// Parse a `Browse` result (a DIDL-Lite document).
pub fn parse_browse(didl: &str) -> Result<Page, Error> {
    let mut page = Page::default();
    let mut folder = Folder::default();
    let mut track = MediaTrack::default();
    // Set by a non-audio `upnp:class` (pictures, videos): the item is dropped.
    let mut skip = false;
    let attr = |attrs: &crate::xml::Attrs, k: &str| {
        attrs
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    walk_attrs(didl, |path, text, attrs| {
        let (Some(last), Some(kind)) = (
            path.last().map(String::as_str),
            path.iter()
                .find(|p| *p == "item" || *p == "container")
                .map(String::as_str),
        ) else {
            return;
        };
        let t = text.trim();
        match (kind, last) {
            ("container", "container") => {
                folder.id = attr(attrs, "id");
                folder.children = attr(attrs, "childCount").parse().ok();
                page.entries
                    .push(Entry::Folder(std::mem::take(&mut folder)));
            }
            ("container", "title") => folder.title = t.into(),
            ("container", "albumArtURI") if folder.art.is_empty() => folder.art = t.into(),
            ("item", "item") => {
                track.id = attr(attrs, "id");
                track.parent = attr(attrs, "parentID");
                let t = std::mem::take(&mut track);
                if !std::mem::take(&mut skip) && !t.url.is_empty() {
                    page.entries.push(Entry::Track(t));
                }
            }
            ("item", "title") => track.title = t.into(),
            ("item", "artist" | "creator") if track.artist.is_empty() => track.artist = t.into(),
            ("item", "album") => track.album = t.into(),
            ("item", "albumArtURI") if track.art.is_empty() => track.art = t.into(),
            ("item", "class") if !t.starts_with("object.item.audioItem") => skip = true,
            ("item", "res") if track.url.is_empty() => {
                let audio = attr(attrs, "protocolInfo");
                if audio.is_empty() || audio.contains("audio/") {
                    track.url = t.into();
                    track.duration = parse_hms(&attr(attrs, "duration")).filter(|d| !d.is_zero());
                }
            }
            _ => {}
        }
    })?;
    Ok(page)
}

/// "H:MM:SS" as the app writes durations.
fn hms(d: Option<Duration>) -> String {
    let s = d.map_or(0, |d| d.as_secs());
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The DIDL-Lite document the app puts in each track's `<Metadata>` (`jm3.i`).
fn track_metadata(list_id: &str, t: &MediaTrack) -> String {
    format!(
        concat!(
            r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" "#,
            r#"xmlns:song="www.linkplay.com/song/" xmlns:custom="www.linkplay.com/custom/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/">"#,
            "<upnp:class>object.item.audioItem.musicTrack</upnp:class>",
            r#"<item id="{list}"><song:id>{id}</song:id><song:singerid></song:singerid><song:albumid>{list}</song:albumid>"#,
            r#"<res protocolInfo="http-get:*:audio/mpeg:DLNA.ORG_PN=MP3;DLNA.ORG_OP=01;" duration="{dur}">{url}</res>"#,
            "<dc:title>{title}</dc:title><upnp:artist>{artist}</upnp:artist><upnp:album>{album}</upnp:album>",
            "<upnp:albumArtURI>{art}</upnp:albumArtURI></item></DIDL-Lite>"
        ),
        list = escape(list_id),
        id = escape(&t.id),
        dur = hms(t.duration),
        url = escape(&t.url),
        title = escape(&t.title),
        artist = escape(&t.artist),
        album = escape(&t.album),
        art = escape(&t.art),
    )
}

/// The queue document for `CreateQueue`: `tracks` as a queue named `name`, starting at
/// `start` (1-based). `list_id` is the folder's object id.
pub fn play_list_xml(name: &str, list_id: &str, tracks: &[MediaTrack], start: u32) -> String {
    let tracks = &tracks[..tracks.len().min(MAX_QUEUE)];
    let art = tracks
        .iter()
        .map(|t| t.art.as_str())
        .find(|a| !a.is_empty());
    let mut s = format!(
        concat!(
            r#"<?xml version="1.0" ?><PlayList><ListName>{name}</ListName><ListInfo>"#,
            "<SourceName>{src}</SourceName><SearchUrl></SearchUrl><TrackNumber>{n}</TrackNumber>",
            "<TotalNumber>{n}</TotalNumber><PicUrl>{art}</PicUrl><StreamType>0</StreamType>",
            "<StreamId>{list}</StreamId><ShowName>{name}</ShowName><PlayMedium>SONGLIST-LOCAL</PlayMedium>",
            "<Quality>0</Quality><StartPlayIndex>{start}</StartPlayIndex></ListInfo><Tracks>"
        ),
        name = escape(name),
        src = UPNP_SOURCE,
        n = tracks.len(),
        art = escape(art.unwrap_or("")),
        list = escape(list_id),
        start = start.clamp(1, tracks.len().max(1) as u32),
    );
    for (i, t) in tracks.iter().enumerate() {
        let n = i + 1;
        s.push_str(&format!(
            "<Track{n}><Source>{UPNP_SOURCE}</Source><Id>{id}</Id><URL>{url}</URL><Metadata>{meta}</Metadata></Track{n}>",
            id = escape(&t.id),
            url = escape(&t.url),
            meta = escape(&track_metadata(list_id, t)),
        ));
    }
    s.push_str("</Tracks></PlayList>");
    s
}

/// The source name the app gives a radio stream it plays by URL.
pub const RADIO_SOURCE: &str = "CustomRadio";

/// The queue document for one radio station, as the app stores a "custom radio" (one track,
/// `ContentType` radio, `Radio` 1).
pub fn station_xml(name: &str, url: &str, art: &str) -> String {
    let meta = format!(
        concat!(
            r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" "#,
            r#"xmlns:song="www.wiimu.com/song/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/">"#,
            "<upnp:class>object.item.audioItem.musicTrack</upnp:class><item><song:bitrate></song:bitrate>",
            "<song:id>{url}</song:id><song:singerid></song:singerid><song:albumid></song:albumid>",
            "<dc:title>{name}</dc:title><upnp:artist></upnp:artist><upnp:creator></upnp:creator>",
            "<upnp:album></upnp:album><upnp:albumArtURI>{art}</upnp:albumArtURI></item></DIDL-Lite>"
        ),
        url = escape(url),
        name = escape(name),
        art = escape(art),
    );
    format!(
        concat!(
            r#"<?xml version="1.0" ?><PlayList><ListName>{name}</ListName><ListInfo>"#,
            "<SourceName>{src}</SourceName><SearchUrl></SearchUrl><TrackNumber>1</TrackNumber>",
            "<TotalNumber>1</TotalNumber><PicUrl>{art}</PicUrl><ShowName>{name}</ShowName>",
            "<ContentType>radio</ContentType><Radio>1</Radio><Quality>0</Quality>",
            "<StartPlayIndex>1</StartPlayIndex></ListInfo><Tracks><Track1><Source>{src}</Source>",
            "<Id>{url}</Id><URL>{url}</URL><Metadata>{meta}</Metadata></Track1></Tracks></PlayList>"
        ),
        name = escape(name),
        src = RADIO_SOURCE,
        art = escape(art),
        url = escape(url),
        meta = escape(&meta),
    )
}

impl Renderer {
    /// Play a radio stream by URL.
    pub async fn play_station(&self, name: &str, url: &str, art: &str) -> Result<(), Error> {
        self.create_queue(&station_xml(name, url, art)).await
    }

    /// Replace what the device plays with a queue document (`CreateQueue`). Firmware with
    /// PlayQueue service 1.2 and later starts at `StartPlayIndex`; older firmware needs
    /// [`Renderer::play_queue_index`] afterwards, as the app does.
    pub async fn create_queue(&self, play_list: &str) -> Result<(), Error> {
        self.call(PLAY_QUEUE, "CreateQueue", &[("QueueContext", play_list)])
            .await
            .map(|_| ())
    }

    /// Play `tracks` from folder `list_id` as a queue named `name`, starting at `start`
    /// (1-based).
    pub async fn play_tracks(
        &self,
        name: &str,
        list_id: &str,
        tracks: &[MediaTrack],
        start: u32,
    ) -> Result<(), Error> {
        self.create_queue(&play_list_xml(name, list_id, tracks, start))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWSE: &str = r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/">
<container id="1$4" parentID="1" restricted="1" searchable="1" childCount="12"><dc:title>Night Drive</dc:title><upnp:class>object.container.album.musicAlbum</upnp:class><upnp:albumArtURI>http://10.0.0.2:8200/AlbumArt/7.jpg</upnp:albumArtURI></container>
<item id="1$4$0" parentID="1$4" restricted="1"><dc:title>Rain &amp; Neon</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class><dc:creator>The Late Shift</dc:creator><upnp:artist>The Late Shift</upnp:artist><upnp:album>Night Drive</upnp:album><upnp:albumArtURI>http://10.0.0.2:8200/AlbumArt/7.jpg</upnp:albumArtURI><res duration="0:04:12.000" protocolInfo="http-get:*:audio/x-flac:*">http://10.0.0.2:8200/MediaItems/31.flac</res></item>
<item id="3$1$0" parentID="3$1" restricted="1"><dc:title>Beach</dc:title><upnp:class>object.item.imageItem.photo</upnp:class><res protocolInfo="http-get:*:image/jpeg:*">http://10.0.0.2:8200/MediaItems/90.jpg</res></item>
</DIDL-Lite>"#;

    #[test]
    fn parses_folders_and_audio_tracks() {
        let page = parse_browse(BROWSE).unwrap();
        assert_eq!(page.entries.len(), 2, "the photo is skipped");
        assert_eq!(
            page.entries[0],
            Entry::Folder(Folder {
                id: "1$4".into(),
                title: "Night Drive".into(),
                children: Some(12),
                art: "http://10.0.0.2:8200/AlbumArt/7.jpg".into(),
            })
        );
        let Entry::Track(t) = &page.entries[1] else {
            panic!("expected a track")
        };
        assert_eq!(t.id, "1$4$0");
        assert_eq!(t.parent, "1$4");
        assert_eq!(t.title, "Rain & Neon");
        assert_eq!(t.artist, "The Late Shift");
        assert_eq!(t.url, "http://10.0.0.2:8200/MediaItems/31.flac");
        assert_eq!(t.duration, Some(Duration::from_secs(252)));
    }

    #[test]
    fn station_matches_the_stored_radio_queue() {
        let xml = station_xml("Harbour FM", "http://stream.example.net/a.mp3?x=1&y=2", "");
        assert!(xml.contains("<SourceName>CustomRadio</SourceName>"));
        assert!(xml.contains("<ContentType>radio</ContentType><Radio>1</Radio>"));
        assert!(xml.contains("<URL>http://stream.example.net/a.mp3?x=1&amp;y=2</URL>"));
        let mut meta = String::new();
        walk_attrs(&xml, |path, text, _| {
            if path.last().map(String::as_str) == Some("Metadata") {
                meta = text.to_string();
            }
        })
        .unwrap();
        let didl = crate::xml::Didl::parse(&meta).unwrap();
        assert_eq!(didl.items[0].title, "Harbour FM");
    }

    #[test]
    fn play_list_matches_the_app_format() {
        let page = parse_browse(BROWSE).unwrap();
        let tracks: Vec<_> = page.tracks().cloned().collect();
        let xml = play_list_xml("Night Drive", "1$4", &tracks, 1);
        assert!(xml.starts_with(r#"<?xml version="1.0" ?><PlayList><ListName>Night Drive</ListName><ListInfo><SourceName>UPnPServer</SourceName>"#));
        assert!(xml.contains("<TrackNumber>1</TrackNumber>"));
        assert!(xml.contains("<StartPlayIndex>1</StartPlayIndex>"));
        assert!(xml.contains("<Track1><Source>UPnPServer</Source><Id>1$4$0</Id><URL>http://10.0.0.2:8200/MediaItems/31.flac</URL><Metadata>&lt;DIDL-Lite "));
        // The metadata is escaped once more inside the document: "&" became "&amp;amp;".
        assert!(xml.contains("&lt;dc:title&gt;Rain &amp;amp; Neon&lt;/dc:title&gt;"));
        assert!(xml.contains(r#"duration=&quot;00:04:12&quot;"#));
        assert!(xml.ends_with("</Track1></Tracks></PlayList>"));
        // It is well-formed, and the metadata parses back.
        let mut meta = String::new();
        walk_attrs(&xml, |path, text, _| {
            if path.last().map(String::as_str) == Some("Metadata") {
                meta = text.to_string();
            }
        })
        .unwrap();
        let didl = crate::xml::Didl::parse(&meta).unwrap();
        assert_eq!(didl.items[0].title, "Rain & Neon");
    }
}
