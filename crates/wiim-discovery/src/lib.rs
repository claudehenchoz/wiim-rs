//! LAN discovery of WiiM / LinkPlay devices.
//!
//! Mirrors the WiiM Home app: an SSDP `M-SEARCH` for UPnP MediaRenderers (filtered to
//! LinkPlay manufacturers via their description) plus an mDNS browse for `_linkplay._tcp`.
//! Every candidate is confirmed with `getStatusEx` before being reported, and devices are
//! de-duplicated by their LinkPlay UUID.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use wiim_proto::{Client, DeviceStatus};
use wiim_upnp::DeviceDescription;

pub const MDNS_SERVICE: &str = "_linkplay._tcp.local.";
const SSDP_ADDR: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(239, 255, 255, 250)), 1900);
const SEARCH_TARGET: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";

/// A confirmed device.
#[derive(Debug, Clone)]
pub struct Found {
    pub ip: IpAddr,
    pub status: DeviceStatus,
    /// UPnP description, when the device was found via SSDP.
    pub description: Option<DeviceDescription>,
    pub via: Via,
    /// The client that confirmed the device: its connection is open and it knows which
    /// endpoint answers, so reuse it rather than building another.
    pub client: Option<Client>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Ssdp,
    Mdns,
    Manual,
}

impl Found {
    /// Stable identity: LinkPlay UUID, falling back to the IP.
    pub fn id(&self) -> String {
        if self.status.uuid.is_empty() {
            self.ip.to_string()
        } else {
            self.status.uuid.clone()
        }
    }
    pub fn name(&self) -> &str {
        if !self.status.device_name.is_empty() {
            &self.status.device_name
        } else if let Some(d) = &self.description {
            &d.friendly_name
        } else {
            "WiiM device"
        }
    }
}

/// Confirm a single IP (also used for manually entered addresses).
pub async fn probe(ip: IpAddr, http: reqwest::Client) -> Option<Found> {
    let client = Client::with_http(ip, http);
    match client.status().await {
        Ok(status) => Some(Found {
            ip,
            status,
            description: None,
            via: Via::Manual,
            client: Some(client),
        }),
        Err(e) => {
            tracing::debug!(%ip, error = %e, "probe failed");
            None
        }
    }
}

struct Shared {
    tx: mpsc::UnboundedSender<Found>,
    seen_ips: Mutex<HashSet<IpAddr>>,
    seen_ids: Mutex<HashSet<String>>,
    http: reqwest::Client,
}

impl Shared {
    /// Returns true the first time an IP is offered.
    fn claim_ip(&self, ip: IpAddr) -> bool {
        self.seen_ips.lock().unwrap().insert(ip)
    }

    /// Ask the device itself (`getStatusEx`); an answer is the confirmation. The UPnP
    /// description, when there is one, is read alongside and never waited for longer
    /// than the status.
    async fn confirm(self: Arc<Self>, ip: IpAddr, location: Option<String>, via: Via) {
        let description = async {
            match &location {
                Some(l) => wiim_upnp::fetch_description(wiim_upnp::shared_http(), l)
                    .await
                    .ok(),
                None => None,
            }
        };
        let (found, description) = tokio::join!(probe(ip, self.http.clone()), description);
        let Some(mut found) = found else {
            // Not a LinkPlay device, or not answering yet: another answer may try again.
            self.seen_ips.lock().unwrap().remove(&ip);
            return;
        };
        found.description = description;
        found.via = via;
        if self.seen_ids.lock().unwrap().insert(found.id()) {
            let _ = self.tx.send(found);
        }
    }
}

/// The SSDP search: `MX: 1` asks devices to answer within a second (the least the
/// protocol allows).
fn m_search(target: &str) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {target}\r\n\r\n"
    )
}

/// When to send the search, from the start: at once, then twice more in case a packet
/// is lost.
const SEARCH_AT: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(150),
    Duration::from_millis(500),
];

/// Listen for SSDP answers to `target` for `window`, calling `on_answer` with each
/// answer's sender and `LOCATION`.
async fn ssdp_search(
    target: &str,
    window: Duration,
    mut on_answer: impl FnMut(IpAddr, String),
) -> std::io::Result<()> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    sock.set_multicast_ttl_v4(4)?;
    let msg = m_search(target);
    let start = tokio::time::Instant::now();
    let deadline = start + window;
    let mut sent = 0;
    let mut buf = [0u8; 2048];
    loop {
        let next_send = SEARCH_AT.get(sent).map(|at| start + *at);
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            _ = tokio::time::sleep_until(next_send.unwrap_or(deadline)), if next_send.is_some() => {
                sent += 1;
                if let Err(e) = sock.send_to(msg.as_bytes(), SSDP_ADDR).await {
                    tracing::warn!(error = %e, "SSDP send failed");
                }
            }
            r = sock.recv_from(&mut buf) => {
                let (n, from) = r?;
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(location) = header(&text, "location") {
                    on_answer(from.ip(), location);
                }
            }
        }
    }
    Ok(())
}

/// Start discovery. Devices are delivered on the returned channel as they are confirmed;
/// the channel closes once `window` has elapsed and all probes have finished.
///
/// `http` is the caller's client for devices ([`Client::default_http`]): each device found
/// carries a [`Client`] on it whose connection is already open. `known` are addresses to
/// ask directly, at once, without waiting for them to answer the search.
///
/// Must be called within a Tokio runtime.
pub fn discover(
    window: Duration,
    http: reqwest::Client,
    known: Vec<IpAddr>,
) -> mpsc::UnboundedReceiver<Found> {
    let (tx, rx) = mpsc::unbounded_channel();
    let shared = Arc::new(Shared {
        tx,
        seen_ips: Mutex::default(),
        seen_ids: Mutex::default(),
        http,
    });
    for ip in known {
        if shared.claim_ip(ip) {
            tokio::spawn(shared.clone().confirm(ip, None, Via::Manual));
        }
    }
    let s1 = shared.clone();
    tokio::spawn(async move {
        let found = |ip, location| {
            if s1.claim_ip(ip) {
                tokio::spawn(s1.clone().confirm(ip, Some(location), Via::Ssdp));
            }
        };
        if let Err(e) = ssdp_search(SEARCH_TARGET, window, found).await {
            tracing::warn!(error = %e, "SSDP discovery failed");
        }
    });
    tokio::spawn(async move {
        if let Err(e) = mdns(shared, window).await {
            tracing::warn!(error = %e, "mDNS discovery failed");
        }
    });
    rx
}

/// Convenience: collect everything found within `window`.
pub async fn discover_all(window: Duration) -> Vec<Found> {
    let mut rx = discover(window, Client::default_http(), Vec::new());
    let mut out = Vec::new();
    while let Some(f) = rx.recv().await {
        out.push(f);
    }
    out
}

/// Find UPnP / DLNA media servers (SSDP `MediaServer:1`) that offer a ContentDirectory,
/// listening for `window`. Each server is delivered once (by UDN), as soon as its
/// description has been read; the channel closes when the search is over.
///
/// Must be called within a Tokio runtime.
pub fn media_servers(window: Duration) -> mpsc::UnboundedReceiver<wiim_upnp::MediaServer> {
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut locations: HashSet<String> = HashSet::new();
        let ids: Arc<Mutex<HashSet<String>>> = Arc::default();
        let connect = |_, location: String| {
            if !locations.insert(location.clone()) {
                return;
            }
            let (tx, ids) = (tx.clone(), ids.clone());
            tokio::spawn(async move {
                let http = wiim_upnp::shared_http().clone();
                match wiim_upnp::MediaServer::connect(http, &location).await {
                    Ok(s) => {
                        if ids.lock().unwrap().insert(s.id().to_string()) {
                            let _ = tx.send(s);
                        }
                    }
                    Err(e) => tracing::debug!(error = %e, "media server description failed"),
                }
            });
        };
        if let Err(e) = ssdp_search(wiim_upnp::MEDIA_SERVER, window, connect).await {
            tracing::warn!(error = %e, "media server search failed");
        }
    });
    rx
}

/// Convenience: every media server found within `window`, by name.
pub async fn discover_media_servers(window: Duration) -> Vec<wiim_upnp::MediaServer> {
    let mut rx = media_servers(window);
    let mut out = Vec::new();
    while let Some(s) = rx.recv().await {
        out.push(s);
    }
    out.sort_by_key(|s| s.name().to_lowercase());
    out
}

fn header(resp: &str, name: &str) -> Option<String> {
    resp.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case(name)
            .then(|| v.trim().to_string())
    })
}

async fn mdns(shared: Arc<Shared>, window: Duration) -> Result<(), mdns_sd::Error> {
    let daemon = mdns_sd::ServiceDaemon::new()?;
    let rx = daemon.browse(MDNS_SERVICE)?;
    let deadline = tokio::time::Instant::now() + window;
    loop {
        let ev = tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            ev = rx.recv_async() => match ev { Ok(ev) => ev, Err(_) => break },
        };
        if let mdns_sd::ServiceEvent::ServiceResolved(svc) = ev {
            for addr in svc
                .addresses
                .iter()
                .filter(|a| a.is_ipv4() && !a.is_loopback())
            {
                let ip = addr.to_ip_addr();
                if shared.claim_ip(ip) {
                    tokio::spawn(shared.clone().confirm(ip, None, Via::Mdns));
                }
            }
        }
    }
    let _ = daemon.stop_browse(MDNS_SERVICE);
    let _ = daemon.shutdown();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ssdp_location_header() {
        let r = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLocation: http://192.168.1.5:49152/description.xml\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";
        assert_eq!(
            header(r, "LOCATION").as_deref(),
            Some("http://192.168.1.5:49152/description.xml")
        );
        assert_eq!(header(r, "server"), None);
    }
}
