use crate::{Command, DeviceStatus, MetaInfo, NameGroupList, PlayerStatus, PresetList, SlaveList};
use serde::de::DeserializeOwned;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP error talking to {host}: {source}")]
    Http {
        host: String,
        source: reqwest::Error,
    },
    #[error("device {host} is not reachable on any known endpoint")]
    Unreachable { host: String },
    #[error("device rejected command `{command}`: {body}")]
    Rejected { command: String, body: String },
    #[error("unexpected response to `{command}`: {source}; body: {body}")]
    Parse {
        command: String,
        body: String,
        source: serde_json::Error,
    },
}

/// `{"status":"Failed"}`, the JSON form of a rejection used by the EQ and settings APIs.
fn is_json_failure(body: &str) -> bool {
    body.starts_with('{')
        && body.len() < 64
        && serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| {
                v.get("status")?
                    .as_str()
                    .map(|s| s.eq_ignore_ascii_case("failed"))
            })
            .unwrap_or(false)
}

/// Escape the few characters that would otherwise change the meaning of the query string
/// (fragment, parameter separator, escapes). Firmware percent-decodes the command; other
/// characters (spaces, quotes, braces) are encoded by URL parsing as usual.
fn escape_command(command: &str) -> std::borrow::Cow<'_, str> {
    if !command.contains(['#', '&', '%', '+']) {
        return command.into();
    }
    let mut out = String::with_capacity(command.len() + 8);
    for c in command.chars() {
        match c {
            '#' => out.push_str("%23"),
            '&' => out.push_str("%26"),
            '%' => out.push_str("%25"),
            '+' => out.push_str("%2B"),
            c => out.push(c),
        }
    }
    out.into()
}

/// Endpoints the WiiM Home app uses.
const SCHEMES: [(&str, Option<u16>); 3] = [("https", None), ("https", Some(4443)), ("http", None)];

/// The harmless command used to find which endpoint answers.
const PROBE: &str = "getStatusEx";

/// A client bound to one device. Cheap to clone; clones share the HTTP pool, the
/// discovered endpoint and the request queue.
///
/// Requests to one device run one at a time. A device answers in a few milliseconds on a
/// connection that is already open, but every extra connection costs a TLS handshake of
/// well over 100 ms on its small processor, so 20 requests in a row are about ten times
/// faster than 20 at once (`wiim bench <ip>` measures this).
#[derive(Clone)]
pub struct Client {
    host: String,
    http: reqwest::Client,
    /// Index into [`SCHEMES`] that last worked.
    endpoint: Arc<Mutex<Option<usize>>>,
    /// One request at a time, first come first served.
    queue: Arc<Semaphore>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").field("host", &self.host).finish()
    }
}

/// The request never reached the device (as opposed to the device answering badly).
fn unreachable(e: &reqwest::Error) -> bool {
    e.is_connect() || e.is_timeout() || e.is_request()
}

impl Client {
    pub fn new(ip: IpAddr) -> Self {
        Self::with_http(ip, Self::default_http())
    }

    /// Share one connection pool across many devices.
    pub fn with_http(ip: IpAddr, http: reqwest::Client) -> Self {
        let host = match ip {
            IpAddr::V4(v4) => v4.to_string(),
            IpAddr::V6(v6) => format!("[{v6}]"),
        };
        Self {
            host,
            http,
            endpoint: Arc::new(Mutex::new(None)),
            queue: Arc::new(Semaphore::new(1)),
        }
    }

    /// A client for a device whose endpoint is already known (see [`Client::endpoint`]),
    /// so its first request skips the probe.
    pub fn with_endpoint(ip: IpAddr, http: reqwest::Client, endpoint: Option<usize>) -> Self {
        let client = Self::with_http(ip, http);
        *client.endpoint.lock().unwrap() = endpoint.filter(|i| *i < SCHEMES.len());
        client
    }

    /// HTTP client configured for WiiM devices: they serve self-signed certificates.
    /// Building one sets up TLS, so build it once and share it.
    pub fn default_http() -> reqwest::Client {
        reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .danger_accept_invalid_hostnames(true)
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(6))
            // Keep the one connection per device open between polls.
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .build()
            .expect("reqwest client")
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    /// Which endpoint answered last (an index to pass to [`Client::with_endpoint`]).
    pub fn endpoint(&self) -> Option<usize> {
        *self.endpoint.lock().unwrap()
    }

    fn url(&self, idx: usize, command: &str) -> String {
        let (scheme, port) = SCHEMES[idx];
        let port = port.map(|p| format!(":{p}")).unwrap_or_default();
        format!(
            "{scheme}://{}{port}/httpapi.asp?command={}",
            self.host,
            escape_command(command)
        )
    }

    async fn request(&self, idx: usize, command: &str) -> Result<String, reqwest::Error> {
        let url = self.url(idx, command);
        tracing::debug!(%url, "send");
        self.http.get(&url).send().await?.text().await
    }

    /// Ask every endpoint but `skip` at once and return the first that answers. The probe
    /// is a read, so asking several endpoints can't run a command twice.
    async fn find_endpoint(&self, skip: Option<usize>) -> Option<usize> {
        let mut probes = tokio::task::JoinSet::new();
        for idx in (0..SCHEMES.len()).filter(|i| Some(*i) != skip) {
            let client = self.clone();
            probes.spawn(async move { client.request(idx, PROBE).await.map(|_| idx) });
        }
        while let Some(answer) = probes.join_next().await {
            if let Ok(Ok(idx)) = answer {
                return Some(idx);
            }
        }
        None
    }

    /// Send a command and return the raw response body.
    pub async fn send_raw(&self, command: &str) -> Result<String, Error> {
        let _turn = self
            .queue
            .acquire()
            .await
            .expect("the queue is never closed");
        let http_error = |source| Error::Http {
            host: self.host.clone(),
            source,
        };
        let known = self.endpoint();
        let mut last_err = None;
        if let Some(idx) = known {
            match self.request(idx, command).await {
                Ok(body) => return self.checked(command, body),
                Err(e) if unreachable(&e) => last_err = Some(e),
                Err(e) => return Err(http_error(e)),
            }
        }
        // First contact, or the known endpoint stopped answering: find one that does.
        let Some(idx) = self.find_endpoint(known).await else {
            return Err(match last_err {
                Some(e) => http_error(e),
                None => Error::Unreachable {
                    host: self.host.clone(),
                },
            });
        };
        *self.endpoint.lock().unwrap() = Some(idx);
        let body = self.request(idx, command).await.map_err(http_error)?;
        self.checked(command, body)
    }

    /// Turn the firmware's ways of saying no into [`Error::Rejected`].
    fn checked(&self, command: &str, body: String) -> Result<String, Error> {
        let trimmed = body.trim();
        if trimmed.eq_ignore_ascii_case("unknown command")
            || trimmed.eq_ignore_ascii_case("failed")
            || is_json_failure(trimmed)
        {
            return Err(Error::Rejected {
                command: command.to_string(),
                body,
            });
        }
        Ok(body)
    }

    pub async fn send(&self, command: &Command) -> Result<String, Error> {
        self.send_raw(&command.to_command_string()).await
    }

    /// Send a command whose reply is expected to be `OK` (anything non-error is accepted).
    pub async fn exec(&self, command: &Command) -> Result<(), Error> {
        self.send(command).await.map(|_| ())
    }

    pub async fn get_json<T: DeserializeOwned>(&self, command: &Command) -> Result<T, Error> {
        let body = self.send(command).await?;
        serde_json::from_str(&body).map_err(|source| Error::Parse {
            command: command.to_command_string().into_owned(),
            body,
            source,
        })
    }

    pub async fn status(&self) -> Result<DeviceStatus, Error> {
        self.get_json(&Command::GetStatusEx).await
    }

    pub async fn player_status(&self) -> Result<PlayerStatus, Error> {
        self.get_json(&Command::GetPlayerStatus).await
    }

    pub async fn meta_info(&self) -> Result<MetaInfo, Error> {
        self.get_json(&Command::GetMetaInfo).await
    }

    pub async fn presets(&self) -> Result<PresetList, Error> {
        self.get_json(&Command::GetPresetInfo).await
    }

    pub async fn slave_list(&self) -> Result<SlaveList, Error> {
        self.get_json(&Command::GetSlaveList).await
    }

    pub async fn name_groups(&self) -> Result<NameGroupList, Error> {
        self.get_json(&Command::GetNameGroupList).await
    }

    /// Extra sync delay of this device within a group, as reported by firmware.
    pub async fn sync_play_extra_delay(&self) -> Result<f64, Error> {
        let v: serde_json::Value = self.get_json(&Command::GetSyncPlayExtraDelay).await?;
        Ok(v.get("SyncPlayExtraDelay")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0))
    }

    pub async fn audio_inputs(&self) -> Result<crate::settings::AudioInputs, Error> {
        self.get_json(&Command::GetAudioInputCapability).await
    }

    pub async fn audio_inputs_enabled(&self) -> Result<crate::settings::AudioInputs, Error> {
        self.get_json(&Command::GetAudioInputEnable).await
    }

    pub async fn audio_outputs(&self) -> Result<crate::settings::AudioOutputs, Error> {
        self.get_json(&Command::GetAudioOutputCapability).await
    }

    pub async fn active_output(&self) -> Result<crate::settings::ActiveOutput, Error> {
        self.get_json(&Command::GetActiveOutput).await
    }

    pub async fn sound_card_modes(&self) -> Result<Vec<crate::settings::SoundCardMode>, Error> {
        self.get_json(&Command::GetSoundCardModes).await
    }

    /// Devices found by the last Bluetooth scan.
    pub async fn bt_scan_result(&self) -> Result<crate::bluetooth::BtList, Error> {
        self.get_json(&Command::BtScanResult).await
    }

    /// Bluetooth devices paired before.
    pub async fn bt_history(&self) -> Result<crate::bluetooth::BtList, Error> {
        self.get_json(&Command::BtHistory).await
    }

    pub async fn bt_status(&self) -> Result<crate::bluetooth::BtStatus, Error> {
        self.get_json(&Command::BtStatus).await
    }

    pub async fn power_mode_time(&self) -> Result<crate::settings::PowerModeTime, Error> {
        self.get_json(&Command::GetPowerModeTime).await
    }

    pub async fn alarm(&self, slot: u8) -> Result<crate::settings::AlarmSlot, Error> {
        self.get_json(&Command::GetAlarmClock(slot)).await
    }

    /// Remaining sleep-timer seconds (`0` = off).
    pub async fn sleep_timer(&self) -> Result<u32, Error> {
        let body = self.send(&Command::GetShutdown).await?;
        Ok(body
            .trim()
            .parse::<f64>()
            .map(|v| v.max(0.0) as u32)
            .unwrap_or(0))
    }

    pub async fn volume_step(&self, kind: crate::settings::VolumeStepKind) -> Result<u8, Error> {
        let v: serde_json::Value = self.get_json(&Command::GetVolumeStep(kind)).await?;
        let key = format!("{}_volume_step", kind.key());
        Ok(v.get(&key)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1)
            .min(100) as u8)
    }

    /// Status light (`LED_SWITCH_GET`: `1` on).
    pub async fn status_light(&self) -> Result<bool, Error> {
        let body = self.send(&Command::GetStatusLight).await?;
        Ok(body.trim() == "1")
    }

    /// Volume indicator light (`VOL_LED_SWITCH_GET`: `1` on).
    pub async fn volume_light(&self) -> Result<bool, Error> {
        let body = self.send(&Command::GetVolumeLight).await?;
        Ok(body.trim() == "1")
    }

    pub async fn low_priority_prompt_disabled(&self) -> Result<bool, Error> {
        let body = self.send(&Command::GetLowPriorityPromptDisabled).await?;
        Ok(body.trim() == "1")
    }

    /// EQ state of one source for one plugin.
    pub async fn eq_state(
        &self,
        source: &str,
        plugin: crate::eq::EqPlugin,
    ) -> Result<crate::eq::EqState, Error> {
        self.get_json(&Command::Eq(crate::eq::EqCommand::Get {
            source: source.into(),
            plugin,
        }))
        .await
    }

    pub async fn eq_presets(
        &self,
        plugin: crate::eq::EqPlugin,
    ) -> Result<crate::eq::EqPresetList, Error> {
        self.get_json(&Command::Eq(crate::eq::EqCommand::Presets { plugin }))
            .await
    }

    /// Left/right balance, -1.0 to 1.0.
    pub async fn balance(&self) -> Result<f32, Error> {
        self.get_json(&Command::GetBalance).await
    }
}

#[cfg(test)]
mod tests {
    use super::{escape_command, is_json_failure};

    #[test]
    fn detects_json_failures() {
        assert!(is_json_failure(r#"{"status":"Failed"}"#));
        assert!(!is_json_failure(r#"{"status":"OK"}"#));
        assert!(!is_json_failure(r#"{"status":"OK","EQStat":"Off"}"#));
    }

    #[test]
    fn escapes_only_query_breaking_characters() {
        assert_eq!(
            escape_command("setDeviceName:Living room"),
            "setDeviceName:Living room"
        );
        assert_eq!(
            escape_command("setDeviceName:R&B #1 50%+"),
            "setDeviceName:R%26B %231 50%25%2B"
        );
    }
}
