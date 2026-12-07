//! Alarms: RenderingControl `GetAlarmQueue` / `SetAlarmQueue` / `DeleteAlarmQueue`.
//!
//! Formats follow the WiiM Home app (`LPAlarmList.getAlarmXml`, `AlarmInfo`,
//! `FragAlarmSetting` in 3.6.14) and were confirmed against a WiiM Amp:
//! - `GetAlarmQueue(AlarmName=TotalAlarmQueue)` returns `<TotalAlarmQueue>` with
//!   `<QueueNumber>` and one `<ItemN><AlarmInfo>…</AlarmInfo></ItemN>` per alarm.
//! - `SetAlarmQueue(AlarmContext=<AlarmInfo>…</AlarmInfo>)` creates or replaces the alarm
//!   with that `<Name>`. The app names alarms `clock_1`…`clock_4`.
//! - `DeleteAlarmQueue(AlarmName=clock_N)` removes one.
//! - `<Time>` is the next time it rings, in UTC, as `yyyy-MM-dd HH:mm:ss`; `<DisplayTime>` is
//!   the same moment in local time.
//! - `<DaysSpecial>` is seven `0`/`1` values joined by `:`, Monday first.
//! - `<PlayTime>` is how long it plays, in seconds (0 = until stopped).

use crate::xml::walk;
use crate::{Error, RENDERING_CONTROL, Renderer};
use chrono::{Datelike, Duration as Days, Local, NaiveDateTime, NaiveTime, TimeZone, Utc};

/// The format of `<Time>` and `<DisplayTime>`.
const FMT: &str = "%Y-%m-%d %H:%M:%S";

/// Alarm names the app uses, in order.
pub const ALARM_NAMES: [&str; 4] = ["clock_1", "clock_2", "clock_3", "clock_4"];

/// What an alarm plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlarmAction {
    /// A stored queue by name (a preset's queue, for example).
    PlayQueue(String),
    /// Switch to an input (`ChangeMode`, `DeviceSource` `line-in`).
    LineIn,
    /// Anything else the device or another app set up; kept as is.
    Other {
        method: String,
        context: String,
        source: String,
        device_source: String,
    },
}

/// One alarm.
#[derive(Debug, Clone, PartialEq)]
pub struct Alarm {
    /// `clock_N`.
    pub name: String,
    /// The user's label (`AlarmAlias`).
    pub alias: String,
    /// When it next rings, local time.
    pub time: NaiveDateTime,
    /// Monday first. All false: rings once.
    pub days: [bool; 7],
    pub action: AlarmAction,
    pub volume: u8,
    /// Seconds; 0 plays until stopped.
    pub play_secs: u32,
    pub enabled: bool,
}

impl Alarm {
    /// Rings once (no repeat days).
    pub fn is_once(&self) -> bool {
        self.days.iter().all(|d| !d)
    }

    /// `1:1:1:1:1:0:0`.
    pub fn days_mask(&self) -> String {
        self.days
            .iter()
            .map(|d| if *d { "1" } else { "0" })
            .collect::<Vec<_>>()
            .join(":")
    }

    /// `Once`, `EveryDay` or `EveryWeek`, as the app derives it from the days.
    pub fn trigger(&self) -> &'static str {
        if self.is_once() {
            "Once"
        } else if self.days.iter().all(|d| *d) {
            "EveryDay"
        } else {
            "EveryWeek"
        }
    }

    /// Move `time` to the next moment at its hour and minute that is after `now` and on one
    /// of its days.
    pub fn reschedule(&mut self, now: NaiveDateTime) {
        self.time = next_time(self.time.time(), &self.days, now);
    }

    /// The `<AlarmInfo>` document `SetAlarmQueue` takes, in the app's element order.
    pub fn to_xml(&self) -> String {
        let esc = |s: &str| quick_xml::escape::escape(s).into_owned();
        let utc = Local
            .from_local_datetime(&self.time)
            .earliest()
            .map(|t| t.with_timezone(&Utc).naive_utc())
            .unwrap_or(self.time);
        let (method, context, source, device_source) = match &self.action {
            AlarmAction::PlayQueue(q) => ("PlayQueue", q.as_str(), "", ""),
            AlarmAction::LineIn => ("ChangeMode", "", "", "line-in"),
            AlarmAction::Other {
                method,
                context,
                source,
                device_source,
            } => (
                method.as_str(),
                context.as_str(),
                source.as_str(),
                device_source.as_str(),
            ),
        };
        let mut s = format!(
            "<AlarmInfo><Name>{}</Name><Time>{}</Time><Trigger>{}</Trigger><DaysSpecial>{}</DaysSpecial><Method>{}</Method><Context>{}</Context>",
            esc(&self.name),
            utc.format(FMT),
            self.trigger(),
            self.days_mask(),
            esc(method),
            esc(context),
        );
        if !source.is_empty() {
            s.push_str(&format!("<Source>{}</Source>", esc(source)));
        }
        if !device_source.is_empty() {
            s.push_str(&format!(
                "<DeviceSource>{}</DeviceSource>",
                esc(device_source)
            ));
        }
        s.push_str(&format!(
            "<Volume>{}</Volume><Enable>{}</Enable><PlayTime>{}</PlayTime><DisplayTime>{}</DisplayTime>",
            self.volume.min(100),
            u8::from(self.enabled),
            self.play_secs,
            self.time.format(FMT),
        ));
        if !self.alias.is_empty() {
            s.push_str(&format!("<AlarmAlias>{}</AlarmAlias>", esc(&self.alias)));
        }
        s.push_str("</AlarmInfo>");
        s
    }
}

/// The next moment at `at` that is after `now` and on one of `days` (any day when none).
pub fn next_time(at: NaiveTime, days: &[bool; 7], now: NaiveDateTime) -> NaiveDateTime {
    let any = days.iter().all(|d| !d);
    (0..8)
        .map(|n| (now.date() + Days::days(n)).and_time(at))
        .find(|t| *t > now && (any || days[t.weekday().num_days_from_monday() as usize]))
        .unwrap_or_else(|| (now.date() + Days::days(1)).and_time(at))
}

/// Now, local time, without seconds below a minute.
pub fn local_now() -> NaiveDateTime {
    Local::now().naive_local()
}

fn parse_time(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.trim(), FMT).ok()
}

/// Parse the `<TotalAlarmQueue>` document (the `AlarmContext` of `GetAlarmQueue`).
pub fn parse_alarms(doc: &str) -> Result<Vec<Alarm>, Error> {
    #[derive(Default)]
    struct Raw {
        name: String,
        alias: String,
        time: String,
        display: String,
        days: String,
        method: String,
        context: String,
        source: String,
        device_source: String,
        volume: String,
        play: String,
        enable: String,
    }
    let mut out = Vec::new();
    let mut cur = Raw::default();
    walk(doc, |path, text| {
        let t = text.trim().to_string();
        match path.last().map(String::as_str) {
            Some("AlarmInfo") => out.push(std::mem::take(&mut cur)),
            _ if !path.iter().any(|p| p == "AlarmInfo") => {}
            Some("Name") => cur.name = t,
            Some("AlarmAlias") => cur.alias = t,
            Some("Time") => cur.time = t,
            Some("DisplayTime") => cur.display = t,
            Some("DaysSpecial") => cur.days = t,
            Some("Method") => cur.method = t,
            Some("Context") => cur.context = t,
            Some("Source") => cur.source = t,
            Some("DeviceSource") => cur.device_source = t,
            Some("Volume") => cur.volume = t,
            Some("PlayTime") => cur.play = t,
            Some("Enable") => cur.enable = t,
            _ => {}
        }
    })?;
    Ok(out
        .into_iter()
        .filter(|r| !r.name.is_empty())
        .map(|r| {
            let mut days = [false; 7];
            for (i, v) in r.days.split(':').take(7).enumerate() {
                days[i] = v.trim() == "1";
            }
            // `Time` is UTC; `DisplayTime` (newer firmware) is already local.
            let time = parse_time(&r.time)
                .map(|t| {
                    Utc.from_utc_datetime(&t)
                        .with_timezone(&Local)
                        .naive_local()
                })
                .or_else(|| parse_time(&r.display))
                .unwrap_or_default();
            let action = match r.method.as_str() {
                "PlayQueue" if !r.context.is_empty() => AlarmAction::PlayQueue(r.context),
                "ChangeMode" if r.device_source == "line-in" => AlarmAction::LineIn,
                _ => AlarmAction::Other {
                    method: r.method,
                    context: r.context,
                    source: r.source,
                    device_source: r.device_source,
                },
            };
            Alarm {
                name: r.name,
                alias: r.alias,
                time,
                days,
                action,
                volume: r.volume.parse().unwrap_or(50),
                play_secs: r.play.parse().unwrap_or(0),
                enabled: r.enable == "1",
            }
        })
        .collect())
}

/// The first `clock_N` not taken by `alarms`, if any.
pub fn free_alarm_name(alarms: &[Alarm]) -> Option<&'static str> {
    ALARM_NAMES
        .into_iter()
        .find(|n| !alarms.iter().any(|a| a.name == *n))
}

/// Local time of a UTC instant.
#[cfg(test)]
fn to_local(t: chrono::DateTime<Utc>) -> NaiveDateTime {
    t.with_timezone(&Local).naive_local()
}

impl Renderer {
    /// Every alarm on the device.
    pub async fn alarms(&self) -> Result<Vec<Alarm>, Error> {
        let r = self
            .call(
                RENDERING_CONTROL,
                "GetAlarmQueue",
                &[("AlarmName", "TotalAlarmQueue")],
            )
            .await?;
        match r.get("AlarmContext") {
            Some(doc) if !doc.trim().is_empty() => parse_alarms(doc),
            _ => Ok(Vec::new()),
        }
    }

    /// Create or replace the alarm with `alarm.name`.
    pub async fn set_alarm(&self, alarm: &Alarm) -> Result<(), Error> {
        self.call(
            RENDERING_CONTROL,
            "SetAlarmQueue",
            &[("AlarmContext", &alarm.to_xml())],
        )
        .await
        .map(drop)
    }

    pub async fn delete_alarm(&self, name: &str) -> Result<(), Error> {
        self.call(
            RENDERING_CONTROL,
            "DeleteAlarmQueue",
            &[("AlarmName", name)],
        )
        .await
        .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap()
    }

    /// Shaped like the hardware's answer.
    const DOC: &str = r#"<?xml version="1.0"?>
<TotalAlarmQueue>
<QueueNumber>2</QueueNumber>
<Item1>
<AlarmInfo>
<Name>clock_1</Name>
<Time>2026-12-08 06:00:00</Time>
<Trigger>EveryWeek</Trigger>
<Method>PlayQueue</Method>
<DaysSpecial>1:1:1:1:1:0:0</DaysSpecial>
<Context>Night Drive_#~2025-05-11 10:05:03</Context>
<Volume>15</Volume>
<DisplayTime>2026-12-08 07:00:00</DisplayTime>
<AlarmAlias>Work days</AlarmAlias>
<Enable>1</Enable>
<PlayTime>1800</PlayTime>
<Snooze>0</Snooze>
</AlarmInfo>
</Item1>
<Item2>
<AlarmInfo>
<Name>clock_2</Name>
<Time>2026-12-12 08:30:00</Time>
<Trigger>Once</Trigger>
<Method>ChangeMode</Method>
<DaysSpecial>0:0:0:0:0:0:0</DaysSpecial>
<Context></Context>
<DeviceSource>line-in</DeviceSource>
<Volume>20</Volume>
<Enable>0</Enable>
<PlayTime>0</PlayTime>
</AlarmInfo>
</Item2>
</TotalAlarmQueue>"#;

    #[test]
    fn parses_the_alarm_list() {
        let a = parse_alarms(DOC).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "clock_1");
        assert_eq!(a[0].alias, "Work days");
        assert_eq!(a[0].days, [true, true, true, true, true, false, false]);
        assert_eq!(
            a[0].action,
            AlarmAction::PlayQueue("Night Drive_#~2025-05-11 10:05:03".into())
        );
        assert_eq!(a[0].volume, 15);
        assert_eq!(a[0].play_secs, 1800);
        assert!(a[0].enabled);
        assert_eq!(a[0].trigger(), "EveryWeek");
        // The UTC `Time` becomes local time.
        assert_eq!(
            a[0].time,
            to_local(Utc.from_utc_datetime(&at(2026, 12, 8, 6, 0)))
        );
        assert_eq!(a[1].action, AlarmAction::LineIn);
        assert!(a[1].is_once());
        assert!(!a[1].enabled);
        assert_eq!(free_alarm_name(&a), Some("clock_3"));
    }

    #[test]
    fn writes_the_apps_format() {
        let mut a = parse_alarms(DOC).unwrap().remove(0);
        a.time = at(2026, 12, 8, 7, 0);
        let x = a.to_xml();
        let utc = Local
            .from_local_datetime(&a.time)
            .earliest()
            .unwrap()
            .with_timezone(&Utc)
            .naive_utc();
        assert!(x.starts_with(&format!(
            "<AlarmInfo><Name>clock_1</Name><Time>{}</Time><Trigger>EveryWeek</Trigger><DaysSpecial>1:1:1:1:1:0:0</DaysSpecial><Method>PlayQueue</Method><Context>Night Drive_#~2025-05-11 10:05:03</Context>",
            utc.format(FMT)
        )));
        assert!(x.contains(
            "<Volume>15</Volume><Enable>1</Enable><PlayTime>1800</PlayTime><DisplayTime>2026-12-08 07:00:00</DisplayTime><AlarmAlias>Work days</AlarmAlias></AlarmInfo>"
        ));
        // Line in names the input instead of a queue.
        let b = parse_alarms(DOC).unwrap().remove(1);
        let x = b.to_xml();
        assert!(x.contains("<Trigger>Once</Trigger>"));
        assert!(x.contains(
            "<Method>ChangeMode</Method><Context></Context><DeviceSource>line-in</DeviceSource>"
        ));
        // What we write reads back the same.
        let back = parse_alarms(&format!(
            "<TotalAlarmQueue><Item1>{}</Item1></TotalAlarmQueue>",
            a.to_xml()
        ))
        .unwrap();
        assert_eq!(back[0], a);
    }

    #[test]
    fn finds_the_next_ring() {
        // Monday 2026-12-07, 08:04.
        let now = at(2026, 12, 7, 8, 4);
        let seven = NaiveTime::from_hms_opt(7, 0, 0).unwrap();
        let nine = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let weekdays = [true, true, true, true, true, false, false];
        let weekend = [false, false, false, false, false, true, true];
        // Once: later today, or tomorrow when the time has passed.
        assert_eq!(next_time(nine, &[false; 7], now), at(2026, 12, 7, 9, 0));
        assert_eq!(next_time(seven, &[false; 7], now), at(2026, 12, 8, 7, 0));
        // Repeating: the next matching day.
        assert_eq!(next_time(seven, &weekdays, now), at(2026, 12, 8, 7, 0));
        assert_eq!(next_time(seven, &weekend, now), at(2026, 12, 12, 7, 0));
        // Friday evening, weekdays only: next Monday.
        assert_eq!(
            next_time(seven, &weekdays, at(2026, 12, 11, 20, 0)),
            at(2026, 12, 14, 7, 0)
        );
    }
}
