//! Internet radio stations from the open radio-browser.info directory.
//!
//! The WiiM Home app browses TuneIn and WiiM Radio, which need the vendor's partner keys.
//! radio-browser.info is a free community directory with a public API and no key. Requests
//! carry only the search terms and a generic client name.

use serde::Deserialize;
use std::time::Duration;

/// Round-robin name for the directory's API servers.
pub const API: &str = "https://all.api.radio-browser.info";
const USER_AGENT: &str = concat!("wiim-rs/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected answer: {0}")]
    Json(#[from] serde_json::Error),
}

/// A station, as the directory lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Station {
    #[serde(rename = "stationuuid")]
    pub id: String,
    pub name: String,
    /// The stream itself, with playlists (`.pls`, `.m3u`) already resolved.
    #[serde(rename = "url_resolved")]
    pub url: String,
    /// Logo URL.
    pub favicon: String,
    #[serde(rename = "countrycode")]
    pub country: String,
    /// Comma-separated genres.
    pub tags: String,
    pub codec: String,
    /// kbit/s; 0 when unknown.
    pub bitrate: u32,
    /// 1 for HLS streams.
    pub hls: u8,
}

impl Station {
    /// "DE · jazz, lounge · MP3 128 kbit/s".
    pub fn summary(&self) -> String {
        let tags: Vec<&str> = self
            .tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .take(3)
            .collect();
        let format = match (self.codec.as_str(), self.bitrate) {
            ("", _) => String::new(),
            (c, 0) => c.to_string(),
            (c, b) => format!("{c} {b} kbit/s"),
        };
        [self.country.clone(), tags.join(", "), format]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// A client for the directory.
#[derive(Debug, Clone)]
pub struct Directory {
    http: reqwest::Client,
    base: String,
}

impl Default for Directory {
    fn default() -> Self {
        Self::new(API)
    }
}

impl Directory {
    pub fn new(base: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest client");
        Self {
            http,
            base: base.trim_end_matches('/').to_string(),
        }
    }

    /// Stations whose name contains `query`, most listened first.
    pub async fn search(&self, query: &str, limit: u32) -> Result<Vec<Station>, Error> {
        let limit = limit.to_string();
        self.get(
            "/json/stations/search",
            &[
                ("name", query),
                ("limit", &limit),
                ("hidebroken", "true"),
                ("order", "clickcount"),
                ("reverse", "true"),
            ],
        )
        .await
    }

    /// Stations tagged with `genre`, most listened first.
    pub async fn by_tag(&self, genre: &str, limit: u32) -> Result<Vec<Station>, Error> {
        let limit = limit.to_string();
        self.get(
            "/json/stations/search",
            &[
                ("tag", genre),
                ("limit", &limit),
                ("hidebroken", "true"),
                ("order", "clickcount"),
                ("reverse", "true"),
            ],
        )
        .await
    }

    /// The most listened stations.
    pub async fn popular(&self, limit: u32) -> Result<Vec<Station>, Error> {
        self.get(&format!("/json/stations/topclick/{limit}"), &[])
            .await
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<Station>, Error> {
        let mut url = format!("{}{path}", self.base);
        for (i, (k, v)) in query.iter().enumerate() {
            url.push(if i == 0 { '?' } else { '&' });
            url.push_str(k);
            url.push('=');
            url.push_str(&encode(v));
        }
        let body = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse(&body)
    }
}

/// Percent-encode a query value.
fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Parse a station list, dropping stations without a playable stream. The device can't play
/// HLS radio from a queue, so HLS stations are dropped too.
pub fn parse(body: &str) -> Result<Vec<Station>, Error> {
    let mut list: Vec<Station> = serde_json::from_str(body)?;
    list.retain(|s| s.url.starts_with("http") && s.hls == 0);
    for s in &mut list {
        s.name = s.name.trim().to_string();
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stations_and_drops_unplayable_ones() {
        let body = r#"[
          {"stationuuid":"a1","name":" Harbour FM ","url_resolved":"http://stream.example.net/harbour.mp3",
           "favicon":"","countrycode":"NL","tags":"jazz,lounge,chill,news","codec":"MP3","bitrate":128,"hls":0,"votes":3},
          {"stationuuid":"a2","name":"No Stream","url_resolved":"","hls":0},
          {"stationuuid":"a3","name":"Segmented","url_resolved":"https://example.net/live.m3u8","hls":1}
        ]"#;
        let list = parse(body).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Harbour FM");
        assert_eq!(
            list[0].summary(),
            "NL · jazz, lounge, chill · MP3 128 kbit/s"
        );
    }

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode("drum & bass/ö"), "drum%20%26%20bass%2F%C3%B6");
    }
}
