//! iCloud calendars over CalDAV (the standard protocol Apple's own clients use).
//!
//! Apple offers no "sign in with Apple" for this: the user creates an app-specific password on
//! appleid.apple.com. The Apple ID and that password live in the Windows Credential Manager
//! (see [`crate::secrets`]); only events and calendar names are cached on disk. Read-only:
//! nothing is ever written to the user's calendars.

use crate::config::write_atomic;
use crate::ics::{self, Occurrence};
use crate::secrets::{self, Secret};
use chrono::{Duration, Utc};
use reqwest::{Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CALENDAR: &str = "calendar://changed";
const CREDENTIAL: &str = "DeskWidgets/iCloud";
const ICLOUD_URL: &str = "https://caldav.icloud.com/";
const SYNC_EVERY: std::time::Duration = std::time::Duration::from_secs(15 * 60);
const MAX_EVENTS: usize = 3000;

const NS_DAV: &str = "DAV:";
const NS_CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const NS_APPLE: &str = "http://apple.com/ns/ical/";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    #[serde(flatten)]
    pub occurrence: Occurrence,
    pub calendar: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarState {
    /// Apple ID of the connected account (no password, ever).
    pub account: Option<String>,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalEvent>,
    pub last_sync_ms: Option<i64>,
    /// Last sync error code: "auth", "offline" or "server".
    pub error: Option<String>,
    #[serde(skip_deserializing)]
    pub syncing: bool,
}

pub struct ICloud {
    client: reqwest::Client,
    base_url: String,
    cache_path: PathBuf,
    state: Mutex<CalendarState>,
    /// One sync at a time.
    running: tokio::sync::Mutex<()>,
}

impl ICloud {
    pub fn new(cache_path: PathBuf) -> Self {
        let mut state: CalendarState = std::fs::read(&cache_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        state.account = secrets::load(CREDENTIAL).map(|s| s.user);
        if state.account.is_none() {
            state = CalendarState::default();
        }
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                // Redirects are followed by hand, so credentials only go to Apple's hosts.
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("DeskWidgets/", env!("CARGO_PKG_VERSION")))
                .build()
                .unwrap_or_default(),
            base_url: base_url(),
            cache_path,
            state: Mutex::new(state),
            running: tokio::sync::Mutex::new(()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CalendarState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> CalendarState {
        self.lock().clone()
    }

    fn save(&self) {
        let state = self.snapshot();
        match serde_json::to_vec(&state) {
            Ok(bytes) => {
                if let Err(e) = write_atomic(&self.cache_path, &bytes) {
                    log::warn!("calendar cache not saved: {e}");
                }
            }
            Err(e) => log::warn!("calendar cache not serialised: {e}"),
        }
    }
}

/// iCloud, or in debug builds a local CalDAV server for testing.
fn base_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("DESKWIDGETS_CALDAV_URL") {
        return url;
    }
    ICLOUD_URL.into()
}

fn emit(app: &AppHandle) {
    let _ = app.emit(EV_CALENDAR, app.state::<ICloud>().snapshot());
}

// ---------------------------------------------------------------------------------------------
// CalDAV

struct Dav<'a> {
    client: &'a reqwest::Client,
    auth: &'a Secret,
}

#[derive(Debug, PartialEq)]
pub enum DavError {
    Auth,
    Offline,
    Server,
}

impl DavError {
    fn code(&self) -> &'static str {
        match self {
            DavError::Auth => "auth",
            DavError::Offline => "offline",
            DavError::Server => "server",
        }
    }
}

/// Credentials may follow a redirect only to the same host, or between Apple's iCloud hosts.
pub fn may_follow(from: &Url, to: &Url) -> bool {
    let icloud = |u: &Url| {
        u.scheme() == "https"
            && u.host_str()
                .is_some_and(|h| h == "icloud.com" || h.ends_with(".icloud.com"))
    };
    (from.scheme() == to.scheme() && from.host_str() == to.host_str() && from.port() == to.port())
        || (icloud(from) && icloud(to))
}

impl Dav<'_> {
    /// Send a WebDAV request; returns the final URL (after redirects) and the body.
    async fn request(
        &self,
        method: &str,
        url: &Url,
        depth: &str,
        body: &str,
    ) -> Result<(Url, String), DavError> {
        let method = Method::from_bytes(method.as_bytes()).map_err(|_| DavError::Server)?;
        let mut url = url.clone();
        for _ in 0..4 {
            let resp = self
                .client
                .request(method.clone(), url.clone())
                .basic_auth(&self.auth.user, Some(&self.auth.password))
                .header("Depth", depth)
                .header("Content-Type", "application/xml; charset=utf-8")
                .body(body.to_string())
                .send()
                .await
                .map_err(|_| DavError::Offline)?;
            let status = resp.status();
            if status.is_redirection() {
                let next = resp
                    .headers()
                    .get("location")
                    .and_then(|l| l.to_str().ok())
                    .and_then(|l| url.join(l).ok())
                    .ok_or(DavError::Server)?;
                if !may_follow(&url, &next) {
                    return Err(DavError::Server);
                }
                url = next;
                continue;
            }
            return match status {
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(DavError::Auth),
                s if s.is_success() => Ok((url, resp.text().await.map_err(|_| DavError::Offline)?)),
                s => {
                    log::info!("caldav {method} {url}: {s}");
                    Err(DavError::Server)
                }
            };
        }
        Err(DavError::Server)
    }

    async fn find_home(&self, base: &Url) -> Result<Url, DavError> {
        const PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#;
        const HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;
        let (at, body) = self.request("PROPFIND", base, "0", PRINCIPAL).await?;
        let principal = href_in(&body, NS_DAV, "current-user-principal")
            .and_then(|h| at.join(&h).ok())
            .ok_or(DavError::Server)?;
        let (at, body) = self.request("PROPFIND", &principal, "0", HOME).await?;
        href_in(&body, NS_CALDAV, "calendar-home-set")
            .and_then(|h| at.join(&h).ok())
            .ok_or(DavError::Server)
    }

    async fn calendars(&self, home: &Url) -> Result<Vec<(Url, CalendarInfo)>, DavError> {
        const LIST: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;
        let (at, body) = self.request("PROPFIND", home, "1", LIST).await?;
        Ok(parse_calendars(&body)
            .into_iter()
            .filter_map(|(href, info)| at.join(&href).ok().map(|u| (u, info)))
            .collect())
    }

    async fn events(&self, calendar: &Url, from: &str, to: &str) -> Result<Vec<String>, DavError> {
        let query = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{from}" end="{to}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
        );
        let (_, body) = self.request("REPORT", calendar, "1", &query).await?;
        Ok(calendar_data(&body))
    }
}

// ---------------------------------------------------------------------------------------------
// XML (WebDAV multistatus)

fn is(n: &roxmltree::Node, ns: &str, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(ns)
}

/// Properties of successful propstats only (failed ones list empty elements).
fn ok_props<'a, 'i>(response: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
    response
        .children()
        .filter(|n| is(n, NS_DAV, "propstat"))
        .filter(|ps| {
            ps.children()
                .find(|n| is(n, NS_DAV, "status"))
                .and_then(|s| s.text())
                .is_none_or(|t| t.contains(" 200"))
        })
        .flat_map(|ps| ps.children().filter(|n| is(n, NS_DAV, "prop")))
        .collect()
}

/// The `href` inside the first `<ns:name>` property of a multistatus.
pub fn href_in(xml: &str, ns: &str, name: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let prop = doc.descendants().find(|n| is(n, ns, name))?;
    prop.descendants()
        .find(|n| is(n, NS_DAV, "href"))
        .and_then(|h| h.text())
        .map(|t| t.trim().to_string())
}

/// Event calendars of a calendar home listing: (href, name and colour).
pub fn parse_calendars(xml: &str) -> Vec<(String, CalendarInfo)> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for resp in doc.descendants().filter(|n| is(n, NS_DAV, "response")) {
        let Some(href) = resp
            .children()
            .find(|n| is(n, NS_DAV, "href"))
            .and_then(|h| h.text())
        else {
            continue;
        };
        let props = ok_props(resp);
        let find = |ns: &str, name: &str| {
            props
                .iter()
                .flat_map(|p| p.children())
                .find(|n| is(n, ns, name))
        };
        let is_calendar = find(NS_DAV, "resourcetype")
            .is_some_and(|rt| rt.children().any(|n| is(&n, NS_CALDAV, "calendar")));
        // Reminders lists are calendars of VTODO only: skip them.
        let has_events = find(NS_CALDAV, "supported-calendar-component-set").is_none_or(|set| {
            set.children()
                .filter(|n| is(n, NS_CALDAV, "comp"))
                .any(|c| c.attribute("name") == Some("VEVENT"))
        });
        if !is_calendar || !has_events {
            continue;
        }
        let name = find(NS_DAV, "displayname")
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Calendrier".into());
        let color = find(NS_APPLE, "calendar-color")
            .and_then(|n| n.text())
            .map(|c| c.trim())
            .filter(|c| c.len() >= 7 && c.starts_with('#'))
            .map(|c| c[..7].to_string());
        out.push((href.trim().to_string(), CalendarInfo { name, color }));
    }
    out
}

/// The iCalendar texts of a calendar-query REPORT.
pub fn calendar_data(xml: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    doc.descendants()
        .filter(|n| is(n, NS_CALDAV, "calendar-data"))
        .filter_map(|n| n.text().map(str::to_string))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Sync

async fn fetch_all(
    client: &reqwest::Client,
    base: &str,
    auth: &Secret,
) -> Result<(Vec<CalendarInfo>, Vec<CalEvent>), DavError> {
    let dav = Dav { client, auth };
    let base = Url::parse(base).map_err(|_| DavError::Server)?;
    let home = dav.find_home(&base).await?;
    let calendars = dav.calendars(&home).await?;
    let now = Utc::now();
    let from = now - Duration::days(35);
    let to = now + Duration::days(183);
    let fmt = |t: chrono::DateTime<Utc>| t.format("%Y%m%dT%H%M%SZ").to_string();
    let mut events = Vec::new();
    for (url, info) in &calendars {
        let texts = match dav.events(url, &fmt(from), &fmt(to)).await {
            Ok(t) => t,
            // One unreadable calendar (shared, deleted meanwhile) must not hide the others.
            Err(DavError::Server) => continue,
            Err(e) => return Err(e),
        };
        for text in texts {
            for occurrence in ics::occurrences(&text, from, to) {
                events.push(CalEvent {
                    occurrence,
                    calendar: info.name.clone(),
                    color: info.color.clone(),
                });
            }
        }
    }
    events.sort_by(|a, b| a.occurrence.start.cmp(&b.occurrence.start));
    events.truncate(MAX_EVENTS);
    Ok((calendars.into_iter().map(|(_, i)| i).collect(), events))
}

/// Sync with the stored account. Quietly does nothing when no account is connected.
pub async fn sync(app: &AppHandle) {
    let svc = app.state::<ICloud>();
    let _one = svc.running.lock().await;
    let Some(auth) = secrets::load(CREDENTIAL) else {
        return;
    };
    svc.lock().syncing = true;
    emit(app);
    let result = fetch_all(&svc.client, &svc.base_url, &auth).await;
    {
        let mut st = svc.lock();
        st.syncing = false;
        st.account = Some(auth.user.clone());
        match result {
            Ok((calendars, events)) => {
                st.calendars = calendars;
                st.events = events;
                st.last_sync_ms = Some(Utc::now().timestamp_millis());
                st.error = None;
            }
            // Keep the last known events: they stay useful offline.
            Err(e) => st.error = Some(e.code().into()),
        }
    }
    svc.save();
    emit(app);
}

/// Background sync: shortly after start, then every 15 minutes.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        loop {
            sync(&app).await;
            tokio::time::sleep(SYNC_EVERY).await;
        }
    });
}

#[tauri::command]
pub fn calendar_events(service: tauri::State<'_, ICloud>) -> CalendarState {
    service.snapshot()
}

#[tauri::command]
pub async fn calendar_sync(app: AppHandle) {
    sync(&app).await;
}

/// Check the Apple ID and app-specific password against iCloud, then store them.
#[tauri::command]
pub async fn icloud_connect(
    app: AppHandle,
    apple_id: String,
    password: String,
) -> Result<CalendarState, String> {
    let apple_id = apple_id.trim().to_string();
    // App-specific passwords are shown as "abcd-efgh-ijkl-mnop"; people often paste spaces.
    let password: String = password.chars().filter(|c| !c.is_whitespace()).collect();
    if !apple_id.contains('@') || apple_id.len() > 254 || password.is_empty() || password.len() > 64
    {
        return Err("invalid".into());
    }
    let auth = Secret {
        user: apple_id,
        password,
    };
    let svc = app.state::<ICloud>();
    {
        let _one = svc.running.lock().await;
        let (calendars, events) = fetch_all(&svc.client, &svc.base_url, &auth)
            .await
            .map_err(|e| e.code().to_string())?;
        secrets::save(CREDENTIAL, &auth)?;
        let mut st = svc.lock();
        *st = CalendarState {
            account: Some(auth.user.clone()),
            calendars,
            events,
            last_sync_ms: Some(Utc::now().timestamp_millis()),
            error: None,
            syncing: false,
        };
    }
    svc.save();
    emit(&app);
    Ok(svc.snapshot())
}

/// Forget the account: credential, cached events and calendars.
#[tauri::command]
pub async fn icloud_disconnect(app: AppHandle) {
    let svc = app.state::<ICloud>();
    let _one = svc.running.lock().await;
    secrets::delete(CREDENTIAL);
    *svc.lock() = CalendarState::default();
    let _ = std::fs::remove_file(&svc.cache_path);
    emit(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME_LISTING: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:">
 <response><href>/123/calendars/</href>
  <propstat><prop><resourcetype><collection/></resourcetype></prop><status>HTTP/1.1 200 OK</status></propstat>
 </response>
 <response><href>/123/calendars/home/</href>
  <propstat><prop>
   <resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype>
   <displayname>Domicile</displayname>
   <calendar-color xmlns="http://apple.com/ns/ical/">#34AADCFF</calendar-color>
   <supported-calendar-component-set xmlns="urn:ietf:params:xml:ns:caldav"><comp name="VEVENT"/></supported-calendar-component-set>
  </prop><status>HTTP/1.1 200 OK</status></propstat>
 </response>
 <response><href>/123/calendars/tasks/</href>
  <propstat><prop>
   <resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype>
   <displayname>Rappels</displayname>
   <supported-calendar-component-set xmlns="urn:ietf:params:xml:ns:caldav"><comp name="VTODO"/></supported-calendar-component-set>
  </prop><status>HTTP/1.1 200 OK</status></propstat>
 </response>
 <response><href>/123/calendars/work/</href>
  <propstat><prop>
   <resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype>
   <displayname>Travail</displayname>
  </prop><status>HTTP/1.1 200 OK</status></propstat>
  <propstat><prop><calendar-color xmlns="http://apple.com/ns/ical/"/></prop><status>HTTP/1.1 404 Not Found</status></propstat>
 </response>
</multistatus>"##;

    #[test]
    fn lists_event_calendars_only() {
        let cals = parse_calendars(HOME_LISTING);
        assert_eq!(
            cals,
            vec![
                (
                    "/123/calendars/home/".to_string(),
                    CalendarInfo {
                        name: "Domicile".into(),
                        color: Some("#34AADC".into())
                    }
                ),
                (
                    "/123/calendars/work/".to_string(),
                    CalendarInfo {
                        name: "Travail".into(),
                        color: None
                    }
                ),
            ]
        );
    }

    #[test]
    fn finds_principal_and_home_hrefs() {
        let principal = r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/123456/principal/</d:href></d:current-user-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        assert_eq!(
            href_in(principal, NS_DAV, "current-user-principal").as_deref(),
            Some("/123456/principal/")
        );
        let home = r#"<multistatus xmlns="DAV:"><response><href>/123456/principal/</href><propstat><prop><calendar-home-set xmlns="urn:ietf:params:xml:ns:caldav"><href xmlns="DAV:">https://p42-caldav.icloud.com:443/123456/calendars/</href></calendar-home-set></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        assert_eq!(
            href_in(home, NS_CALDAV, "calendar-home-set").as_deref(),
            Some("https://p42-caldav.icloud.com:443/123456/calendars/")
        );
        assert_eq!(href_in("not xml", NS_DAV, "x"), None);
    }

    #[test]
    fn extracts_calendar_data() {
        let report = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>/c/1.ics</d:href><d:propstat><d:prop><c:calendar-data>BEGIN:VCALENDAR&#13;
END:VCALENDAR</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        assert_eq!(
            calendar_data(report),
            vec!["BEGIN:VCALENDAR\r\nEND:VCALENDAR".to_string()]
        );
    }

    #[test]
    fn credentials_follow_only_trusted_redirects() {
        let u = |s: &str| Url::parse(s).unwrap();
        assert!(may_follow(
            &u("https://caldav.icloud.com/"),
            &u("https://p42-caldav.icloud.com/1/")
        ));
        assert!(may_follow(
            &u("http://127.0.0.1:5232/"),
            &u("http://127.0.0.1:5232/user/")
        ));
        assert!(!may_follow(
            &u("https://caldav.icloud.com/"),
            &u("https://evil.example/")
        ));
        assert!(!may_follow(
            &u("https://caldav.icloud.com/"),
            &u("http://p42-caldav.icloud.com/")
        ));
        assert!(!may_follow(
            &u("https://caldav.icloud.com/"),
            &u("https://icloud.com.evil.example/")
        ));
    }
}
