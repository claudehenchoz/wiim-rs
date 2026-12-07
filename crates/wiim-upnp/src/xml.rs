//! Small streaming XML helpers built on quick-xml. UPnP documents are shallow, so we track
//! the element path by local name and collect text.

use crate::{DeviceDescription, Error, Service};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashMap;

pub fn escape(s: &str) -> String {
    quick_xml::escape::escape(s).into_owned()
}

fn resolve_entity(name: &str) -> Option<String> {
    Some(match name {
        "lt" => "<".into(),
        "gt" => ">".into(),
        "amp" => "&".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        _ => {
            let num = name.strip_prefix('#')?;
            let code = match num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => num.parse().ok()?,
            };
            char::from_u32(code)?.to_string()
        }
    })
}

/// Walk `xml`, calling `on_text(path, text)` when an element closes, where `path` is the
/// stack of local element names (including the closing element) and `text` its direct text.
pub(crate) fn walk(xml: &str, mut on_close: impl FnMut(&[String], &str)) -> Result<(), Error> {
    walk_attrs(xml, |path, text, _| on_close(path, text))
}

/// Attributes of an element, by local name.
pub(crate) type Attrs = Vec<(String, String)>;

fn attrs_of(e: &quick_xml::events::BytesStart<'_>) -> Attrs {
    e.attributes()
        .flatten()
        .map(|a| {
            let key = a.key.local_name().as_ref().to_string();
            let value = quick_xml::escape::unescape(&a.value)
                .map(|v| v.into_owned())
                .unwrap_or_else(|_| a.value.to_string());
            (key, value)
        })
        .collect()
}

/// [`walk`], also passing the closing element's attributes.
pub(crate) fn walk_attrs(
    xml: &str,
    mut on_close: impl FnMut(&[String], &str, &Attrs),
) -> Result<(), Error> {
    let mut reader = Reader::from_str(xml);
    let mut path: Vec<String> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let mut attrs: Vec<Attrs> = Vec::new();
    loop {
        match reader.read_event().map_err(|e| Error::Xml(e.to_string()))? {
            Event::Start(e) => {
                path.push(e.local_name().as_ref().to_string());
                texts.push(String::new());
                attrs.push(attrs_of(&e));
            }
            Event::Empty(e) => {
                path.push(e.local_name().as_ref().to_string());
                on_close(&path, "", &attrs_of(&e));
                path.pop();
            }
            Event::Text(t) => {
                if let Some(cur) = texts.last_mut() {
                    cur.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                let name = r.xml10_content();
                if let Some(cur) = texts.last_mut() {
                    match resolve_entity(&name) {
                        Some(s) => cur.push_str(&s),
                        None => {
                            cur.push('&');
                            cur.push_str(&name);
                            cur.push(';');
                        }
                    }
                }
            }
            Event::CData(c) => {
                if let Some(cur) = texts.last_mut() {
                    cur.push_str(&c.into_inner());
                }
            }
            Event::End(_) => {
                let text = texts.pop().unwrap_or_default();
                let a = attrs.pop().unwrap_or_default();
                on_close(&path, &text, &a);
                path.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}

pub fn parse_description(body: &str) -> Result<DeviceDescription, Error> {
    let mut d = DeviceDescription::default();
    let mut svc = Service::default();
    // Only the root device's fields (root/device/x), not embedded devices.
    walk(body, |path, text| {
        let names: Vec<&str> = path.iter().map(String::as_str).collect();
        match names.as_slice() {
            ["root", "device", field] => {
                let t = text.trim().to_string();
                match *field {
                    "friendlyName" => d.friendly_name = t,
                    "manufacturer" => d.manufacturer = t,
                    "modelName" => d.model_name = t,
                    "modelNumber" => d.model_number = t,
                    "UDN" => d.udn = t,
                    _ => {}
                }
            }
            [.., "serviceList", "service", field] => {
                let t = text.trim().to_string();
                match *field {
                    "serviceType" => svc.service_type = t,
                    "controlURL" => svc.control_url = t,
                    "eventSubURL" => svc.event_sub_url = t,
                    _ => {}
                }
            }
            [.., "serviceList", "service"] => d.services.push(std::mem::take(&mut svc)),
            _ => {}
        }
    })?;
    Ok(d)
}

/// Extract output arguments from `<s:Body><u:XResponse>...</u:XResponse></s:Body>`.
pub fn parse_action_response(body: &str) -> Result<HashMap<String, String>, Error> {
    if let Some(detail) = fault_detail(body) {
        return Err(Error::Fault {
            action: String::new(),
            detail,
        });
    }
    let mut out = HashMap::new();
    walk(body, |path, text| {
        if let [.., body, _resp, arg] = path
            && body == "Body"
        {
            out.insert(arg.clone(), text.to_string());
        }
    })?;
    Ok(out)
}

pub fn fault_detail(body: &str) -> Option<String> {
    if !body.contains("Fault") {
        return None;
    }
    let (mut code, mut desc, mut faultstring) = (String::new(), String::new(), String::new());
    walk(body, |path, text| match path.last().map(String::as_str) {
        Some("errorCode") => code = text.trim().into(),
        Some("errorDescription") => desc = text.trim().into(),
        Some("faultstring") => faultstring = text.trim().into(),
        _ => {}
    })
    .ok()?;
    let s = format!("{code} {desc}").trim().to_string();
    Some(if s.is_empty() { faultstring } else { s })
}

/// A DIDL-Lite metadata document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Didl {
    pub items: Vec<DidlItem>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DidlItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_art_uri: String,
    pub res: String,
    /// `<res duration="H:MM:SS">`, when given.
    pub duration: Option<std::time::Duration>,
    pub class: String,
}

impl Didl {
    pub fn parse(xml: &str) -> Result<Self, Error> {
        let mut d = Didl::default();
        let mut cur = DidlItem::default();
        walk_attrs(xml, |path, text, attrs| {
            let Some(last) = path.last().map(String::as_str) else {
                return;
            };
            let in_item = path.iter().any(|p| p == "item" || p == "container");
            if !in_item {
                return;
            }
            let t = text.trim();
            match last {
                "item" | "container" => d.items.push(std::mem::take(&mut cur)),
                "title" => cur.title = t.into(),
                "artist" | "creator" if cur.artist.is_empty() => cur.artist = t.into(),
                "album" => cur.album = t.into(),
                "albumArtURI" => cur.album_art_uri = t.into(),
                "res" if cur.res.is_empty() => {
                    cur.res = t.into();
                    cur.duration = attrs
                        .iter()
                        .find(|(k, _)| k == "duration")
                        .and_then(|(_, v)| crate::parse_hms(v))
                        .filter(|d| !d.is_zero());
                }
                "class" => cur.class = t.into(),
                _ => {}
            }
        })?;
        Ok(d)
    }
}
