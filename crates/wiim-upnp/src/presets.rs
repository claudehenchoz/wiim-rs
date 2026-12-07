//! Preset keys: the vendor PlayQueue `GetKeyMapping` / `SetKeyMapping` pair.
//!
//! The device stores presets as one `<KeyList>` document (`ListName` `KeyMappingQueue`). Key
//! `N` is preset `N`; `<Key0>` is unused. A key holds a `<Name>` that refers to a stored
//! queue (or, for a radio station, its own `<Url>` and `<Metadata>`), plus `<PicUrl>`,
//! `<Source>`, `<ContentType>`, `<RoutineId>`, `<Shuffle>` and `<Loop>`. An empty key holds
//! only `<RoutineId>Empty</RoutineId>`.
//!
//! The WiiM Home app edits presets by writing the whole list back (`va3.r` in 3.6.14):
//! `<?xml version="1.0"?><KeyList><ListName>KeyMappingQueue</ListName><MaxNumber>33</MaxNumber>
//! <Key0></Key0><Key1>…</Key1>…</KeyList>`. This module keeps each key's body exactly as the
//! device sent it, so moving or clearing presets never re-encodes their content.

use crate::xml::walk;
use crate::{Error, PLAY_QUEUE, Renderer};
use quick_xml::Reader;
use quick_xml::events::Event;

/// The body of a cleared key, as the app writes it.
pub const EMPTY_KEY: &str = "<RoutineId>Empty</RoutineId>";

/// The preset list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyMap {
    /// `MaxNumber` (33 on current firmware).
    pub max: u32,
    /// Keys 1…n in order; `keys[0]` is preset 1.
    pub keys: Vec<PresetKey>,
}

/// One preset key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetKey {
    /// The key's body, exactly as the device sent it (or [`EMPTY_KEY`]).
    pub raw: String,
    /// The stored name, such as `Radio One_#~2025-09-15 12:51:50`.
    pub name: String,
    pub source: String,
    pub pic_url: String,
    pub content_type: String,
    pub url: String,
}

impl PresetKey {
    /// A key with nothing on it.
    pub fn empty() -> Self {
        Self {
            raw: EMPTY_KEY.into(),
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.name.trim().is_empty()
    }

    /// The name without the `_#~<date>` suffix the device appends.
    pub fn display_name(&self) -> &str {
        self.name.split("_#~").next().unwrap_or(&self.name).trim()
    }

    fn parse(raw: &str) -> Self {
        let mut k = Self {
            raw: raw.to_string(),
            ..Self::default()
        };
        let doc = format!("<Key>{raw}</Key>");
        let _ = walk(&doc, |path, text| {
            if path.len() != 2 {
                return;
            }
            let t = text.trim().to_string();
            match path[1].as_str() {
                "Name" => k.name = t,
                "Source" => k.source = t,
                "PicUrl" => k.pic_url = t,
                "ContentType" => k.content_type = t,
                "Url" => k.url = t,
                _ => {}
            }
        });
        k
    }
}

impl KeyMap {
    /// Parse the `<KeyList>` document (the `QueueContext` of `GetKeyMapping`).
    pub fn parse(doc: &str) -> Result<Self, Error> {
        let mut map = KeyMap {
            max: 33,
            keys: Vec::new(),
        };
        // (key number, body)
        let mut found: Vec<(u32, String)> = Vec::new();
        let mut reader = Reader::from_str(doc);
        let mut depth = 0usize;
        // The key being read: its number and where its body starts.
        let mut open: Option<(u32, usize)> = None;
        let mut max_text = false;
        let key_number =
            |name: &str| -> Option<u32> { name.strip_prefix("Key").and_then(|n| n.parse().ok()) };
        loop {
            let before = reader.buffer_position() as usize;
            let event = reader.read_event().map_err(|e| Error::Xml(e.to_string()))?;
            let after = reader.buffer_position() as usize;
            match event {
                Event::Start(e) => {
                    depth += 1;
                    let name = e.local_name().as_ref().to_string();
                    if depth == 2 && open.is_none() {
                        if let Some(n) = key_number(&name) {
                            open = Some((n, after));
                        }
                        max_text = name == "MaxNumber";
                    }
                }
                Event::Empty(e) => {
                    if depth == 1
                        && let Some(n) = key_number(e.local_name().as_ref())
                    {
                        found.push((n, String::new()));
                    }
                }
                Event::Text(t) if max_text => {
                    if let Ok(v) = t.xml10_content().trim().parse() {
                        map.max = v;
                    }
                }
                Event::End(_) => {
                    if depth == 2
                        && let Some((n, start)) = open.take()
                    {
                        found.push((n, doc[start..before].to_string()));
                    }
                    max_text = false;
                    depth = depth.saturating_sub(1);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        found.retain(|(n, _)| *n > 0);
        found.sort_by_key(|(n, _)| *n);
        let last = found.last().map_or(0, |(n, _)| *n);
        map.keys = (1..=last)
            .map(|n| match found.iter().find(|(k, _)| *k == n) {
                Some((_, raw)) if !raw.trim().is_empty() => PresetKey::parse(raw),
                // Keep a blank key as the device wrote it.
                Some((_, raw)) => PresetKey {
                    raw: raw.clone(),
                    ..PresetKey::default()
                },
                None => PresetKey::empty(),
            })
            .collect();
        Ok(map)
    }

    /// The document `SetKeyMapping` takes, in the app's format.
    pub fn to_xml(&self) -> String {
        let mut s =
            String::from(r#"<?xml version="1.0"?><KeyList><ListName>KeyMappingQueue</ListName>"#);
        s.push_str(&format!("<MaxNumber>{}</MaxNumber><Key0></Key0>", self.max));
        for (i, k) in self.keys.iter().enumerate() {
            let n = i + 1;
            s.push_str(&format!("<Key{n}>{}</Key{n}>", k.raw));
        }
        s.push_str("</KeyList>");
        s
    }

    /// Preset `n` (1-based).
    pub fn get(&self, n: u32) -> Option<&PresetKey> {
        self.keys.get((n as usize).checked_sub(1)?)
    }

    /// Exchange presets `a` and `b` (1-based); moving a preset to an empty number is a swap
    /// with that empty key.
    pub fn swap(&mut self, a: u32, b: u32) -> bool {
        let (Some(i), Some(j)) = ((a as usize).checked_sub(1), (b as usize).checked_sub(1)) else {
            return false;
        };
        if i >= self.keys.len() || j >= self.keys.len() || i == j {
            return false;
        }
        self.keys.swap(i, j);
        true
    }

    /// Empty preset `n` (1-based).
    pub fn clear(&mut self, n: u32) -> bool {
        match (n as usize)
            .checked_sub(1)
            .and_then(|i| self.keys.get_mut(i))
        {
            Some(k) => {
                *k = PresetKey::empty();
                true
            }
            None => false,
        }
    }
}

impl Renderer {
    /// Read the preset list.
    pub async fn key_mapping(&self) -> Result<KeyMap, Error> {
        let r = self.call(PLAY_QUEUE, "GetKeyMapping", &[]).await?;
        let doc = r
            .get("QueueContext")
            .ok_or_else(|| Error::Xml("GetKeyMapping: no QueueContext".into()))?;
        KeyMap::parse(doc)
    }

    /// Write the whole preset list.
    pub async fn set_key_mapping(&self, map: &KeyMap) -> Result<(), Error> {
        self.call(
            PLAY_QUEUE,
            "SetKeyMapping",
            &[("QueueContext", &map.to_xml())],
        )
        .await
        .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like the hardware's answer, with made-up stations.
    const DOC: &str = r#"<?xml version="1.0"?>
<KeyList>
<ListName>KeyMappingQueue</ListName>
<MaxNumber>33</MaxNumber>
<Key0></Key0>
<Key1>
<Name>Radio One_#~2025-09-15 12:51:50</Name>
<Url>http://radio.example/one.mp3</Url>
<Metadata>&lt;DIDL-Lite&gt;&lt;item&gt;&lt;dc:title&gt;Radio One &amp;amp; Two&lt;/dc:title&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</Metadata>
<Source>CustomRadio</Source>
<RoutineId>Empty</RoutineId>
<ContentType>station</ContentType>
<Loop>0</Loop>
<Shuffle>0</Shuffle>
</Key1>
<Key2>
<RoutineId>Empty</RoutineId>
</Key2>
<Key3>
<Name>Night Drive_#~2025-05-11 10:16:00</Name>
<PicUrl>http://art.example/nd.jpg</PicUrl>
<Source>UPnPServer</Source>
<RoutineId>Empty</RoutineId>
<Shuffle>0</Shuffle>
<Loop>0</Loop>
</Key3>
<Key4/>
</KeyList>"#;

    #[test]
    fn parses_the_key_list() {
        let m = KeyMap::parse(DOC).unwrap();
        assert_eq!(m.max, 33);
        assert_eq!(m.keys.len(), 4);
        let one = m.get(1).unwrap();
        assert_eq!(one.display_name(), "Radio One");
        assert_eq!(one.source, "CustomRadio");
        assert_eq!(one.content_type, "station");
        assert_eq!(one.url, "http://radio.example/one.mp3");
        assert!(m.get(2).unwrap().is_empty());
        let three = m.get(3).unwrap();
        assert_eq!(three.display_name(), "Night Drive");
        assert_eq!(three.pic_url, "http://art.example/nd.jpg");
        assert!(m.get(4).unwrap().is_empty());
        assert_eq!(m.get(4).unwrap().raw, "");
    }

    #[test]
    fn keeps_each_key_body_verbatim() {
        let m = KeyMap::parse(DOC).unwrap();
        let raw = &m.get(1).unwrap().raw;
        // Still escaped exactly as the device sent it.
        assert!(raw.contains("&lt;dc:title&gt;Radio One &amp;amp; Two&lt;/dc:title&gt;"));
        let xml = m.to_xml();
        assert!(xml.starts_with(
            r#"<?xml version="1.0"?><KeyList><ListName>KeyMappingQueue</ListName><MaxNumber>33</MaxNumber><Key0></Key0><Key1>"#
        ));
        assert!(xml.contains(&format!("<Key1>{raw}</Key1>")));
        assert!(xml.contains("<Key2>\n<RoutineId>Empty</RoutineId>\n</Key2>"));
        assert!(xml.contains("<Key4></Key4>"));
        assert!(xml.ends_with("</KeyList>"));
        // Reading what we write gives the same list.
        assert_eq!(KeyMap::parse(&xml).unwrap(), m);
    }

    #[test]
    fn swaps_and_clears() {
        let mut m = KeyMap::parse(DOC).unwrap();
        assert!(m.swap(1, 2));
        assert!(m.get(1).unwrap().is_empty());
        assert_eq!(m.get(2).unwrap().display_name(), "Radio One");
        assert!(!m.swap(2, 9));
        assert!(!m.swap(0, 1));
        assert!(m.clear(3));
        assert!(m.get(3).unwrap().is_empty());
        assert!(
            m.to_xml()
                .contains("<Key3><RoutineId>Empty</RoutineId></Key3>")
        );
        assert!(!m.clear(9));
    }
}
