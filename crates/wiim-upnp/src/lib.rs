//! Minimal UPnP client for WiiM renderers.
//!
//! WiiM devices expose a UPnP MediaRenderer at `http://<ip>:49152/description.xml`
//! (the WiiM Home app rewrites 59152 to 49152 on some firmware). Besides the standard
//! AVTransport / RenderingControl / ConnectionManager services there is a vendor
//! `urn:schemas-wiimu-com:service:PlayQueue:1` service used for queues, presets and alarms.

mod alarms;
mod media;
mod presets;
mod queue;
mod xml;

pub use alarms::{
    ALARM_NAMES, Alarm, AlarmAction, free_alarm_name, local_now, next_time, parse_alarms,
};
pub use media::{
    CONTENT_DIRECTORY, Entry, Folder, MAX_QUEUE, MEDIA_SERVER, MediaServer, MediaTrack, Page, ROOT,
    parse_browse, play_list_xml,
};
pub use presets::{EMPTY_KEY, KeyMap, PresetKey};
pub use queue::{CURRENT_QUEUE, Queue, QueueTrack, parse_queue};
pub use xml::{Didl, DidlItem};

use std::collections::HashMap;
use std::time::Duration;

pub const AV_TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
pub const RENDERING_CONTROL: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
pub const PLAY_QUEUE: &str = "urn:schemas-wiimu-com:service:PlayQueue:1";

/// Ports to probe for the device description, in order.
pub const DESCRIPTION_PORTS: [u16; 2] = [49152, 59152];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("XML error: {0}")]
    Xml(String),
    #[error("SOAP fault from {action}: {detail}")]
    Fault { action: String, detail: String },
    #[error("service {0} not offered by device")]
    MissingService(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Service {
    pub service_type: String,
    pub control_url: String,
    pub event_sub_url: String,
}

/// Parsed `description.xml`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceDescription {
    /// Absolute URL the description was fetched from; relative URLs resolve against it.
    pub location: String,
    pub friendly_name: String,
    pub manufacturer: String,
    pub model_name: String,
    pub model_number: String,
    pub udn: String,
    pub services: Vec<Service>,
}

impl DeviceDescription {
    pub fn parse(location: &str, body: &str) -> Result<Self, Error> {
        let mut d = xml::parse_description(body)?;
        d.location = location.to_string();
        Ok(d)
    }

    /// Heuristic: is this a LinkPlay/WiiM renderer?
    pub fn is_linkplay(&self) -> bool {
        let m = self.manufacturer.to_ascii_lowercase();
        m.contains("linkplay") || m.contains("wiim") || self.service(PLAY_QUEUE).is_some()
    }

    pub fn service(&self, service_type: &str) -> Option<&Service> {
        self.services
            .iter()
            .find(|s| s.service_type == service_type)
    }

    /// Resolve a (possibly relative) URL against the description location.
    pub fn absolute(&self, url: &str) -> String {
        if url.starts_with("http://") || url.starts_with("https://") {
            return url.to_string();
        }
        // scheme://host:port
        let base_end = self
            .location
            .find("://")
            .map(|i| i + 3)
            .and_then(|i| self.location[i..].find('/').map(|j| i + j));
        let base = base_end
            .map(|e| &self.location[..e])
            .unwrap_or(&self.location);
        if url.starts_with('/') {
            format!("{base}{url}")
        } else {
            format!("{base}/{url}")
        }
    }
}

/// UPnP client for one device.
#[derive(Debug, Clone)]
pub struct Renderer {
    http: reqwest::Client,
    pub description: DeviceDescription,
}

/// An HTTP client for UPnP calls. It opens a new connection for every request: the device's
/// UPnP server closes idle keep-alive connections without notice, and reusing one fails with
/// "connection closed before message completed".
pub fn default_http() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(5))
        .pool_max_idle_per_host(0)
        .build()
        .expect("reqwest client")
}

/// The process-wide UPnP client. Building a client sets up TLS, so every UPnP request
/// shares this one instead of building its own.
pub fn shared_http() -> &'static reqwest::Client {
    static HTTP: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    HTTP.get_or_init(default_http)
}

/// Fetch and parse a device description from an explicit URL.
pub async fn fetch_description(
    http: &reqwest::Client,
    location: &str,
) -> Result<DeviceDescription, Error> {
    let body = http
        .get(location)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    DeviceDescription::parse(location, &body)
}

impl Renderer {
    /// Locate the description on the well-known WiiM ports.
    pub async fn connect(http: reqwest::Client, host: &str) -> Result<Self, Error> {
        let mut last = None;
        for port in DESCRIPTION_PORTS {
            let loc = format!("http://{host}:{port}/description.xml");
            match fetch_description(&http, &loc).await {
                Ok(description) => return Ok(Self { http, description }),
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("at least one port"))
    }

    pub fn from_description(http: reqwest::Client, description: DeviceDescription) -> Self {
        Self { http, description }
    }

    /// Invoke a SOAP action and return the response's output arguments.
    pub async fn call(
        &self,
        service_type: &str,
        action: &str,
        args: &[(&str, &str)],
    ) -> Result<HashMap<String, String>, Error> {
        let svc = self
            .description
            .service(service_type)
            .ok_or_else(|| Error::MissingService(service_type.to_string()))?;
        let url = self.description.absolute(&svc.control_url);
        soap(&self.http, &url, service_type, action, args).await
    }
}

/// POST a SOAP action to `url` and return the response's output arguments.
pub(crate) async fn soap(
    http: &reqwest::Client,
    url: &str,
    service_type: &str,
    action: &str,
    args: &[(&str, &str)],
) -> Result<HashMap<String, String>, Error> {
    {
        let mut body = String::with_capacity(512);
        body.push_str(r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body>"#);
        body.push_str(&format!(r#"<u:{action} xmlns:u="{service_type}">"#));
        for (k, v) in args {
            body.push_str(&format!("<{k}>{}</{k}>", xml::escape(v)));
        }
        body.push_str(&format!("</u:{action}></s:Body></s:Envelope>"));
        let resp = http
            .post(url)
            .header("Content-Type", r#"text/xml; charset="utf-8""#)
            .header("SOAPACTION", format!("\"{service_type}#{action}\""))
            .body(body)
            .send()
            .await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(Error::Fault {
                action: action.to_string(),
                detail: xml::fault_detail(&text).unwrap_or(text),
            });
        }
        xml::parse_action_response(&text)
    }
}

impl Renderer {
    /// AVTransport `GetPositionInfo`: track duration/position (`H:MM:SS`) and metadata.
    pub async fn position_info(&self) -> Result<PositionInfo, Error> {
        let r = self
            .call(AV_TRANSPORT, "GetPositionInfo", &[("InstanceID", "0")])
            .await?;
        Ok(PositionInfo {
            track_duration: r.get("TrackDuration").and_then(|s| parse_hms(s)),
            rel_time: r.get("RelTime").and_then(|s| parse_hms(s)),
            metadata: r
                .get("TrackMetaData")
                .and_then(|m| Didl::parse(m).ok())
                .and_then(|d| d.items.into_iter().next()),
        })
    }

    /// AVTransport `GetTransportInfo`: `PLAYING`, `PAUSED_PLAYBACK`, `STOPPED`, `TRANSITIONING`.
    pub async fn transport_state(&self) -> Result<String, Error> {
        let r = self
            .call(AV_TRANSPORT, "GetTransportInfo", &[("InstanceID", "0")])
            .await?;
        Ok(r.get("CurrentTransportState").cloned().unwrap_or_default())
    }

    pub async fn volume(&self) -> Result<u8, Error> {
        let r = self
            .call(
                RENDERING_CONTROL,
                "GetVolume",
                &[("InstanceID", "0"), ("Channel", "Master")],
            )
            .await?;
        Ok(r.get("CurrentVolume")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PositionInfo {
    pub track_duration: Option<Duration>,
    pub rel_time: Option<Duration>,
    pub metadata: Option<DidlItem>,
}

/// Parse `H:MM:SS[.fff]`.
pub fn parse_hms(s: &str) -> Option<Duration> {
    let mut parts = s.trim().split(':');
    let h: u64 = parts.next()?.parse().ok()?;
    let m: u64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Duration::from_secs(h * 3600 + m * 60) + Duration::from_secs_f64(sec))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESC: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
 <specVersion><major>1</major><minor>0</minor></specVersion>
 <device>
  <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
  <friendlyName>Living Room &amp; Kitchen</friendlyName>
  <manufacturer>Linkplay Technology Inc.</manufacturer>
  <modelName>WiiM Ultra</modelName>
  <modelNumber>WiiM_Ultra</modelNumber>
  <UDN>uuid:FF970016-0000-0000-0000-000000000000</UDN>
  <serviceList>
   <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>
     <serviceId>urn:upnp-org:serviceId:AVTransport</serviceId>
     <controlURL>/upnp/control/rendertransport1</controlURL>
     <eventSubURL>/upnp/event/rendertransport1</eventSubURL></service>
   <service><serviceType>urn:schemas-wiimu-com:service:PlayQueue:1</serviceType>
     <controlURL>/upnp/control/PlayQueue1</controlURL>
     <eventSubURL>/upnp/event/PlayQueue1</eventSubURL></service>
  </serviceList>
 </device>
</root>"#;

    #[test]
    fn parses_description() {
        let d = DeviceDescription::parse("http://192.168.1.5:49152/description.xml", DESC).unwrap();
        assert_eq!(d.friendly_name, "Living Room & Kitchen");
        assert_eq!(d.model_name, "WiiM Ultra");
        assert_eq!(d.udn, "uuid:FF970016-0000-0000-0000-000000000000");
        assert_eq!(d.services.len(), 2);
        assert!(d.is_linkplay());
        assert_eq!(
            d.absolute(&d.service(AV_TRANSPORT).unwrap().control_url),
            "http://192.168.1.5:49152/upnp/control/rendertransport1"
        );
    }

    #[test]
    fn parses_soap_response_with_embedded_didl() {
        let resp = r#"<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body>
<u:GetPositionInfoResponse xmlns:u="urn:schemas-upnp-org:service:AVTransport:1">
<Track>1</Track><TrackDuration>0:03:20</TrackDuration>
<TrackMetaData>&lt;DIDL-Lite xmlns:dc=&quot;http://purl.org/dc/elements/1.1/&quot; xmlns:upnp=&quot;urn:schemas-upnp-org:metadata-1-0/upnp/&quot;&gt;&lt;item&gt;&lt;dc:title&gt;Song &amp;amp; Dance&lt;/dc:title&gt;&lt;upnp:artist&gt;Band&lt;/upnp:artist&gt;&lt;upnp:album&gt;LP&lt;/upnp:album&gt;&lt;upnp:albumArtURI&gt;http://x/a.jpg&lt;/upnp:albumArtURI&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</TrackMetaData>
<RelTime>0:01:02.500</RelTime></u:GetPositionInfoResponse></s:Body></s:Envelope>"#;
        let r = xml::parse_action_response(resp).unwrap();
        assert_eq!(r["TrackDuration"], "0:03:20");
        let didl = Didl::parse(&r["TrackMetaData"]).unwrap();
        let item = &didl.items[0];
        assert_eq!(item.title, "Song & Dance");
        assert_eq!(item.artist, "Band");
        assert_eq!(item.album_art_uri, "http://x/a.jpg");
        assert_eq!(
            parse_hms(&r["RelTime"]),
            Some(Duration::from_millis(62_500))
        );
    }

    #[test]
    fn parses_fault() {
        let f = r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><detail><UPnPError><errorCode>401</errorCode><errorDescription>Invalid Action</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#;
        assert_eq!(xml::fault_detail(f).as_deref(), Some("401 Invalid Action"));
    }
}
