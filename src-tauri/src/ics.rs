//! Minimal iCalendar (RFC 5545) reading for calendar events: VEVENT properties, dates and
//! times, and the common recurrence rules, expanded over a time window.
//!
//! Times with a TZID are read as the machine's local time (no time zone database is shipped):
//! exact for calendars kept in the user's own zone, which is the usual case. UTC and floating
//! times are exact.

use chrono::{
    DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc,
    Weekday,
};
use serde::{Deserialize, Serialize};

/// One occurrence of an event, ready for the widgets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub uid: String,
    pub title: String,
    pub location: Option<String>,
    pub all_day: bool,
    /// All-day: "YYYY-MM-DD". Timed: RFC 3339 in UTC.
    pub start: String,
    /// Exclusive end, same format as `start`.
    pub end: String,
}

/// A date or a date-time as written in the file.
#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    Date(NaiveDate),
    Utc(NaiveDateTime),
    /// Floating or TZID time: local wall-clock time.
    Local(NaiveDateTime),
}

impl When {
    fn naive(self) -> NaiveDateTime {
        match self {
            When::Date(d) => d.and_time(NaiveTime::MIN),
            When::Utc(t) | When::Local(t) => t,
        }
    }
    fn with_naive(self, t: NaiveDateTime) -> When {
        match self {
            When::Date(_) => When::Date(t.date()),
            When::Utc(_) => When::Utc(t),
            When::Local(_) => When::Local(t),
        }
    }
    fn to_utc(self) -> DateTime<Utc> {
        match self {
            When::Utc(t) => Utc.from_utc_datetime(&t),
            When::Date(_) | When::Local(_) => Local
                .from_local_datetime(&self.naive())
                .earliest()
                .map(|t| t.with_timezone(&Utc))
                // A time skipped by a DST change: an hour later exists.
                .unwrap_or_else(|| Utc.from_utc_datetime(&(self.naive() + Duration::hours(1)))),
        }
    }
    fn format(self) -> String {
        match self {
            When::Date(d) => d.format("%Y-%m-%d").to_string(),
            _ => self
                .to_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        }
    }
}

#[derive(Debug, Default, Clone)]
struct RawEvent {
    uid: String,
    summary: String,
    location: Option<String>,
    start: Option<When>,
    end: Option<When>,
    duration: Option<Duration>,
    rrule: Option<String>,
    exdates: Vec<When>,
    recurrence_id: Option<When>,
    cancelled: bool,
}

/// Unfold continuation lines (a line starting with a space or tab continues the previous one).
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        out.push(line.to_string());
    }
    out
}

/// "DTSTART;TZID=Europe/Paris:20261212T100000" -> ("DTSTART", [("TZID", "Europe/Paris")], value)
/// A content line: name, parameters and value.
type Property = (String, Vec<(String, String)>, String);

fn split_property(line: &str) -> Option<Property> {
    // The value starts at the first ':' outside double quotes.
    let mut in_quotes = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.to_ascii_uppercase();
    let params = parts
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string()))
        .collect();
    Some((name, params, value.to_string()))
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_when(params: &[(String, String)], value: &str) -> Option<When> {
    let value = value.trim();
    let is_date = params
        .iter()
        .any(|(k, v)| k == "VALUE" && v.eq_ignore_ascii_case("DATE"))
        || value.len() == 8;
    if is_date {
        return NaiveDate::parse_from_str(value.get(..8)?, "%Y%m%d")
            .ok()
            .map(When::Date);
    }
    if let Some(utc) = value.strip_suffix('Z') {
        return NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S")
            .ok()
            .map(When::Utc);
    }
    NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
        .ok()
        .map(When::Local)
}

/// RFC 5545 durations such as "PT1H30M", "P1D", "-PT15M", "P2W".
pub fn parse_duration(v: &str) -> Option<Duration> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let v = v.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut num = String::new();
    let mut in_time = false;
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            unit => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (unit, in_time) {
                    ('W', false) => Duration::weeks(n),
                    ('D', false) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    Some(if neg { -total } else { total })
}

fn parse_events(text: &str) -> Vec<RawEvent> {
    let mut events = Vec::new();
    let mut current: Option<RawEvent> = None;
    // Nested components (VALARM inside VEVENT) must not overwrite the event's properties.
    let mut depth_inside = 0usize;
    for line in unfold(text) {
        let Some((name, params, value)) = split_property(&line) else {
            continue;
        };
        match (name.as_str(), value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => {
                current = Some(RawEvent::default());
                depth_inside = 0;
                continue;
            }
            ("END", "VEVENT") => {
                if let Some(ev) = current.take() {
                    events.push(ev);
                }
                continue;
            }
            ("BEGIN", _) if current.is_some() => {
                depth_inside += 1;
                continue;
            }
            ("END", _) if current.is_some() => {
                depth_inside = depth_inside.saturating_sub(1);
                continue;
            }
            _ => {}
        }
        let Some(ev) = current.as_mut() else { continue };
        if depth_inside > 0 {
            continue;
        }
        match name.as_str() {
            "UID" => ev.uid = value,
            "SUMMARY" => ev.summary = unescape(&value),
            "LOCATION" => {
                let l = unescape(&value);
                ev.location = (!l.trim().is_empty()).then_some(l);
            }
            "DTSTART" => ev.start = parse_when(&params, &value),
            "DTEND" => ev.end = parse_when(&params, &value),
            "DURATION" => ev.duration = parse_duration(&value),
            "RRULE" => ev.rrule = Some(value),
            "EXDATE" => ev
                .exdates
                .extend(value.split(',').filter_map(|v| parse_when(&params, v))),
            "RECURRENCE-ID" => ev.recurrence_id = parse_when(&params, &value),
            "STATUS" => ev.cancelled = value.eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    events
}

#[derive(Debug, Default)]
struct Rule {
    freq: String,
    interval: i64,
    count: Option<usize>,
    until: Option<When>,
    by_day: Vec<(i32, Weekday)>,
    by_month_day: Vec<u32>,
}

fn weekday(code: &str) -> Option<Weekday> {
    Some(match code {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

fn parse_rule(v: &str) -> Option<Rule> {
    let mut rule = Rule {
        interval: 1,
        ..Default::default()
    };
    for part in v.split(';') {
        let (k, val) = part.split_once('=')?;
        match k.to_ascii_uppercase().as_str() {
            "FREQ" => rule.freq = val.to_ascii_uppercase(),
            "INTERVAL" => rule.interval = val.parse().ok().filter(|n: &i64| *n > 0)?,
            "COUNT" => rule.count = val.parse().ok(),
            "UNTIL" => rule.until = parse_when(&[], val),
            "BYDAY" => {
                for d in val.split(',') {
                    let d = d.trim().to_ascii_uppercase();
                    let (n, code) = d.split_at(d.len().saturating_sub(2));
                    let n = if n.is_empty() { 0 } else { n.parse().ok()? };
                    rule.by_day.push((n, weekday(code)?));
                }
            }
            "BYMONTHDAY" => {
                rule.by_month_day = val.split(',').filter_map(|d| d.parse().ok()).collect()
            }
            _ => {}
        }
    }
    matches!(
        rule.freq.as_str(),
        "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY"
    )
    .then_some(rule)
}

fn add_months(year: i32, month: u32, add: i64) -> (i32, u32) {
    let total = year as i64 * 12 + (month as i64 - 1) + add;
    (
        total.div_euclid(12) as i32,
        (total.rem_euclid(12) + 1) as u32,
    )
}

/// `n`-th `wd` of a month (negative: from the end).
fn nth_weekday(year: i32, month: u32, n: i32, wd: Weekday) -> Option<NaiveDate> {
    if n > 0 {
        NaiveDate::from_weekday_of_month_opt(year, month, wd, n as u8)
    } else {
        let (ny, nm) = add_months(year, month, 1);
        let last = NaiveDate::from_ymd_opt(ny, nm, 1)?.pred_opt()?;
        let back = (last.weekday().num_days_from_monday() + 7 - wd.num_days_from_monday()) % 7;
        let d = last - Duration::days(back as i64 + 7 * (-n as i64 - 1));
        (d.month() == month).then_some(d)
    }
}

/// Start times of a recurring event, in order, from its first occurrence. Bounded.
fn recurrence_starts(
    start: NaiveDateTime,
    rule: &Rule,
    until: NaiveDateTime,
) -> Vec<NaiveDateTime> {
    const MAX_PERIODS: i64 = 5000;
    let time = start.time();
    let mut out = Vec::new();
    let limit = rule
        .until
        .map(|u| u.naive())
        .map_or(until, |u| u.min(until));
    let count = rule.count.unwrap_or(usize::MAX);
    let mut produced = 0usize;
    for k in 0..MAX_PERIODS {
        let mut candidates: Vec<NaiveDate> = match rule.freq.as_str() {
            "DAILY" => vec![start.date() + Duration::days(k * rule.interval)],
            "WEEKLY" => {
                let week_start = start.date()
                    - Duration::days(start.weekday().num_days_from_monday() as i64)
                    + Duration::weeks(k * rule.interval);
                if rule.by_day.is_empty() {
                    vec![start.date() + Duration::weeks(k * rule.interval)]
                } else {
                    rule.by_day
                        .iter()
                        .map(|(_, wd)| {
                            week_start + Duration::days(wd.num_days_from_monday() as i64)
                        })
                        .collect()
                }
            }
            "MONTHLY" => {
                let (y, m) = add_months(start.year(), start.month(), k * rule.interval);
                if !rule.by_day.is_empty() {
                    rule.by_day
                        .iter()
                        .filter_map(|&(n, wd)| nth_weekday(y, m, if n == 0 { 1 } else { n }, wd))
                        .collect()
                } else if !rule.by_month_day.is_empty() {
                    rule.by_month_day
                        .iter()
                        .filter_map(|&d| NaiveDate::from_ymd_opt(y, m, d))
                        .collect()
                } else {
                    NaiveDate::from_ymd_opt(y, m, start.day())
                        .into_iter()
                        .collect()
                }
            }
            _ => {
                let y = start.year() + (k * rule.interval) as i32;
                NaiveDate::from_ymd_opt(y, start.month(), start.day())
                    .into_iter()
                    .collect()
            }
        };
        candidates.sort();
        candidates.dedup();
        for d in candidates {
            let t = d.and_time(time);
            if t < start {
                continue;
            }
            if t > limit || produced >= count {
                return out;
            }
            out.push(t);
            produced += 1;
        }
    }
    out
}

/// All event occurrences of an iCalendar text overlapping [`from`, `to`).
pub fn occurrences(text: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Occurrence> {
    let events = parse_events(text);
    // Modified instances of recurring events replace the occurrence they were moved from.
    let overridden: Vec<(String, NaiveDateTime)> = events
        .iter()
        .filter_map(|e| e.recurrence_id.map(|r| (e.uid.clone(), r.naive())))
        .collect();
    let mut out = Vec::new();
    for ev in &events {
        let Some(start) = ev.start else { continue };
        if ev.cancelled {
            continue;
        }
        let length = match (ev.end, ev.duration) {
            (Some(end), _) => end.naive() - start.naive(),
            (None, Some(d)) => d,
            (None, None) if matches!(start, When::Date(_)) => Duration::days(1),
            (None, None) => Duration::zero(),
        }
        .max(Duration::zero());
        let starts: Vec<When> = match ev.rrule.as_deref().and_then(parse_rule) {
            Some(rule) if ev.recurrence_id.is_none() => {
                // Local wall-clock search horizon, with a day of margin for time zones.
                let horizon = to.naive_utc() + Duration::days(1);
                recurrence_starts(start.naive(), &rule, horizon)
                    .into_iter()
                    .filter(|t| !ev.exdates.iter().any(|x| x.naive() == *t))
                    .filter(|t| !overridden.iter().any(|(u, r)| *u == ev.uid && r == t))
                    .map(|t| start.with_naive(t))
                    .collect()
            }
            _ => vec![start],
        };
        for s in starts {
            let e = s.with_naive(s.naive() + length);
            let all_day = matches!(s, When::Date(_));
            let (su, eu) = (s.to_utc(), e.to_utc());
            let overlaps = if su == eu {
                su >= from && su < to
            } else {
                su < to && eu > from
            };
            if overlaps {
                out.push(Occurrence {
                    uid: ev.uid.clone(),
                    title: if ev.summary.trim().is_empty() {
                        "Sans titre".into()
                    } else {
                        ev.summary.clone()
                    },
                    location: ev.location.clone(),
                    all_day,
                    start: s.format(),
                    end: e.format(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn cal(body: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{body}END:VCALENDAR\r\n")
    }

    #[test]
    fn reads_simple_and_all_day_events() {
        let text = cal(concat!(
            "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Dentiste\\, Dr B\r\nLOCATION:Rouen\r\n",
            "DTSTART:20261215T090000Z\r\nDTEND:20261215T100000Z\r\n",
            "BEGIN:VALARM\r\nSUMMARY:Rappel\r\nEND:VALARM\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Vacances\r\nDTSTART;VALUE=DATE:20261224\r\n",
            "DTEND;VALUE=DATE:20261226\r\nEND:VEVENT\r\n",
        ));
        let o = occurrences(
            &text,
            utc("2026-12-01T00:00:00Z"),
            utc("2027-01-01T00:00:00Z"),
        );
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].title, "Dentiste, Dr B");
        assert_eq!(o[0].location.as_deref(), Some("Rouen"));
        assert_eq!(o[0].start, "2026-12-15T09:00:00Z");
        assert_eq!(o[0].end, "2026-12-15T10:00:00Z");
        assert!(o[1].all_day);
        assert_eq!(
            (o[1].start.as_str(), o[1].end.as_str()),
            ("2026-12-24", "2026-12-26")
        );
    }

    #[test]
    fn unfolds_and_skips_cancelled_and_out_of_range() {
        let text = cal(concat!(
            "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Long\r\n  titre\r\nDTSTART:20261215T090000Z\r\n",
            "DURATION:PT30M\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:c\r\nSTATUS:CANCELLED\r\nDTSTART:20261216T090000Z\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:d\r\nDTSTART:20250101T090000Z\r\nEND:VEVENT\r\n",
        ));
        let o = occurrences(
            &text,
            utc("2026-12-01T00:00:00Z"),
            utc("2027-01-01T00:00:00Z"),
        );
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].title, "Long titre");
        assert_eq!(o[0].end, "2026-12-15T09:30:00Z");
    }

    #[test]
    fn expands_weekly_rules_with_exceptions() {
        let text = cal(concat!(
            "BEGIN:VEVENT\r\nUID:sport\r\nSUMMARY:Sport\r\nDTSTART:20261201T180000Z\r\n",
            "DTEND:20261201T190000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH;COUNT=6\r\n",
            "EXDATE:20261203T180000Z\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:sport\r\nRECURRENCE-ID:20261208T180000Z\r\nSUMMARY:Sport décalé\r\n",
            "DTSTART:20261208T200000Z\r\nDTEND:20261208T210000Z\r\nEND:VEVENT\r\n",
        ));
        let o = occurrences(
            &text,
            utc("2026-11-01T00:00:00Z"),
            utc("2027-02-01T00:00:00Z"),
        );
        let starts: Vec<&str> = o.iter().map(|e| e.start.as_str()).collect();
        // Tue 1, (Thu 3 excluded), Tue 8 moved, Thu 10, Tue 15, Thu 17: COUNT=6 includes both.
        assert_eq!(
            starts,
            [
                "2026-12-01T18:00:00Z",
                "2026-12-10T18:00:00Z",
                "2026-12-15T18:00:00Z",
                "2026-12-17T18:00:00Z",
                "2026-12-08T20:00:00Z",
            ]
        );
        assert_eq!(o[4].title, "Sport décalé");
    }

    #[test]
    fn expands_monthly_yearly_and_daily_rules() {
        let text = cal(concat!(
            "BEGIN:VEVENT\r\nUID:m\r\nSUMMARY:Réunion\r\nDTSTART:20260105T080000Z\r\n",
            "RRULE:FREQ=MONTHLY;BYDAY=1MO\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:last\r\nSUMMARY:Bilan\r\nDTSTART:20261127T080000Z\r\n",
            "RRULE:FREQ=MONTHLY;BYDAY=-1FR\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:y\r\nSUMMARY:Anniversaire\r\nDTSTART;VALUE=DATE:19900110\r\n",
            "RRULE:FREQ=YEARLY\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Pilule\r\nDTSTART:20261230T070000Z\r\n",
            "RRULE:FREQ=DAILY;INTERVAL=2;UNTIL=20270104T070000Z\r\nEND:VEVENT\r\n",
        ));
        let o = occurrences(
            &text,
            utc("2026-12-01T00:00:00Z"),
            utc("2027-02-01T00:00:00Z"),
        );
        let of = |uid: &str| -> Vec<String> {
            o.iter()
                .filter(|e| e.uid == uid)
                .map(|e| e.start.clone())
                .collect()
        };
        assert_eq!(of("m"), ["2026-12-07T08:00:00Z", "2027-01-04T08:00:00Z"]);
        assert_eq!(of("last"), ["2026-12-25T08:00:00Z", "2027-01-29T08:00:00Z"]);
        assert_eq!(of("y"), ["2027-01-10"]);
        assert_eq!(
            of("d"),
            [
                "2026-12-30T07:00:00Z",
                "2027-01-01T07:00:00Z",
                "2027-01-03T07:00:00Z"
            ]
        );
    }

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("P1D"), Some(Duration::days(1)));
        assert_eq!(parse_duration("P2W"), Some(Duration::weeks(2)));
        assert_eq!(parse_duration("-PT15M"), Some(Duration::minutes(-15)));
        assert_eq!(parse_duration("1H"), None);
    }
}
