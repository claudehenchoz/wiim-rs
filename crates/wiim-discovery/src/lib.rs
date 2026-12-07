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
    upnp_http: reqwest::Client,
}

impl Shared {
    /// Returns true the first time an IP is offered.
    fn claim_ip(&self, ip: IpAddr) -> bool {
        self.seen_ips.lock().unwrap().insert(ip)
    }

    async fn confirm(
        self: Arc<Self>,
        ip: IpAddr,
        description: Option<DeviceDescription>,
        via: Via,
    ) {
        let Some(mut found) = probe(ip, self.http.clone()).await else {
            return;
        };
        found.description = description;
        found.via = via;
        if self.seen_ids.lock().unwrap().insert(found.id()) {
            let _ = self.tx.send(found);
        }
    }
}

/// Start discovery. Devices are delivered on the returned channel as they are confirmed;
/// the channel closes once `window` has elapsed and all probes have finished.
///
/// Must be called within a Tokio runtime.
pub fn discover(window: Duration) -> mpsc::UnboundedReceiver<Found> {
    let (tx, rx) = mpsc::unbounded_channel();
    let shared = Arc::new(Shared {
        tx,
        seen_ips: Mutex::default(),
        seen_ids: Mutex::default(),
        http: Client::default_http(),
        upnp_http: wiim_upnp::default_http(),
    });
    let s1 = shared.clone();
    tokio::spawn(async move {
        if let Err(e) = ssdp(s1, window).await {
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
    let mut rx = discover(window);
    let mut out = Vec::new();
    while let Some(f) = rx.recv().await {
        out.push(f);
    }
    out
}

async fn ssdp(shared: Arc<Shared>, window: Duration) -> std::io::Result<()> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    sock.set_multicast_ttl_v4(4)?;
    let msg = format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {SEARCH_TARGET}\r\n\r\n"
    );
    let deadline = tokio::time::Instant::now() + window;
    let mut resend = tokio::time::interval(Duration::from_millis(700));
    let mut sent = 0;
    let mut buf = [0u8; 2048];
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            _ = resend.tick(), if sent < 3 => {
                sent += 1;
                if let Err(e) = sock.send_to(msg.as_bytes(), SSDP_ADDR).await {
                    tracing::warn!(error = %e, "SSDP send failed");
                }
            }
            r = sock.recv_from(&mut buf) => {
                let (n, from) = r?;
                let text = String::from_utf8_lossy(&buf[..n]);
                let Some(location) = header(&text, "location") else { continue };
                let ip = from.ip();
                if !shared.claim_ip(ip) { continue; }
                let s = shared.clone();
                tokio::spawn(async move {
                    match wiim_upnp::fetch_description(&s.upnp_http, &location).await {
                        Ok(d) if d.is_linkplay() => s.confirm(ip, Some(d), Via::Ssdp).await,
                        Ok(d) => {
                            tracing::debug!(%ip, manufacturer = %d.manufacturer, "ignoring non-LinkPlay renderer");
                            // allow mDNS to still claim it if it advertises _linkplay
                            s.seen_ips.lock().unwrap().remove(&ip);
                        }
                        Err(e) => {
                            tracing::debug!(%ip, error = %e, "description fetch failed");
                            s.seen_ips.lock().unwrap().remove(&ip);
                        }
                    }
                });
            }
        }
    }
    Ok(())
}

/// Find UPnP / DLNA media servers (SSDP `MediaServer:1`) that offer a ContentDirectory,
/// listening for `window`. Each server is reported once, by UDN.
pub async fn discover_media_servers(window: Duration) -> Vec<wiim_upnp::MediaServer> {
    let mut locations = Vec::new();
    if let Err(e) = ssdp_locations(wiim_upnp::MEDIA_SERVER, window, &mut locations).await {
        tracing::warn!(error = %e, "media server search failed");
    }
    let http = wiim_upnp::default_http();
    let found = locations.into_iter().map(|location| {
        let http = http.clone();
        tokio::spawn(async move { wiim_upnp::MediaServer::connect(http, &location).await })
    });
    let mut out: Vec<wiim_upnp::MediaServer> = Vec::new();
    for task in found.collect::<Vec<_>>() {
        match task.await {
            Ok(Ok(s)) if !out.iter().any(|o| o.id() == s.id()) => out.push(s),
            Ok(Err(e)) => tracing::debug!(error = %e, "media server description failed"),
            _ => {}
        }
    }
    out.sort_by_key(|s| s.name().to_lowercase());
    out
}

/// Collect the distinct `LOCATION`s answering an SSDP search for `target`.
async fn ssdp_locations(
    target: &str,
    window: Duration,
    out: &mut Vec<String>,
) -> std::io::Result<()> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    sock.set_multicast_ttl_v4(4)?;
    let msg = format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {target}\r\n\r\n"
    );
    let deadline = tokio::time::Instant::now() + window;
    let mut resend = tokio::time::interval(Duration::from_millis(700));
    let mut sent = 0;
    let mut buf = [0u8; 2048];
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            _ = resend.tick(), if sent < 3 => {
                sent += 1;
                sock.send_to(msg.as_bytes(), SSDP_ADDR).await?;
            }
            r = sock.recv_from(&mut buf) => {
                let (n, _) = r?;
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(location) = header(&text, "location")
                    && !out.contains(&location)
                {
                    out.push(location);
                }
            }
        }
    }
    Ok(())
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
