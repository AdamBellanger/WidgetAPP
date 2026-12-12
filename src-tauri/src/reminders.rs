//! Reminders: persisted list, a Rust scheduler that survives restarts, native toasts with
//! snooze actions, and `reminder://changed` / `reminder://due` events for the widget.
//!
//! Times are local wall-clock times (`NaiveDateTime`): "every day at 08:00" stays at 08:00
//! across daylight-saving changes.

use crate::config::write_atomic;
use crate::state;
use chrono::{Days, Duration, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

pub const EV_CHANGED: &str = "reminder://changed";
pub const EV_DUE: &str = "reminder://due";
/// Upper bound for one scheduler sleep, so clock changes and sleep/resume are caught quickly.
const MAX_SLEEP: std::time::Duration = std::time::Duration::from_secs(60);
/// A reminder fired this late (app closed, PC asleep) is announced as missed.
const LATE_AFTER: Duration = Duration::minutes(2);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Recurrence {
    #[default]
    None,
    Daily,
    Weekly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub note: String,
    /// Next occurrence, local wall-clock time.
    pub due: NaiveDateTime,
    #[serde(default)]
    pub recurrence: Recurrence,
    #[serde(default)]
    pub snoozed_until: Option<NaiveDateTime>,
    /// One-shot reminder already fired.
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub last_fired: Option<NaiveDateTime>,
}

/// When the reminder should fire next, if ever.
pub fn fire_time(r: &Reminder) -> Option<NaiveDateTime> {
    (!r.done).then(|| r.snoozed_until.unwrap_or(r.due))
}

pub fn is_due(r: &Reminder, now: NaiveDateTime) -> bool {
    fire_time(r).is_some_and(|t| t <= now)
}

/// First occurrence strictly after `now`, stepping `step_days` from `due`.
pub fn next_after(due: NaiveDateTime, step_days: u64, now: NaiveDateTime) -> NaiveDateTime {
    if due > now {
        return due;
    }
    // Jump close to `now` in one go (reminders may be months old), then step.
    let elapsed = (now.date() - due.date()).num_days().max(0) as u64;
    let mut next = due
        .checked_add_days(Days::new(elapsed / step_days * step_days))
        .unwrap_or(due);
    while next <= now {
        next = next.checked_add_days(Days::new(step_days)).unwrap_or(next);
        if next <= due {
            break; // overflow guard
        }
    }
    next
}

/// State after the reminder fired at `now`.
pub fn after_fire(r: &Reminder, now: NaiveDateTime) -> Reminder {
    let mut r = r.clone();
    r.snoozed_until = None;
    r.last_fired = Some(now);
    match r.recurrence {
        Recurrence::None => r.done = true,
        Recurrence::Daily => r.due = next_after(r.due, 1, now),
        Recurrence::Weekly => r.due = next_after(r.due, 7, now),
    }
    r
}

pub fn snooze(r: &Reminder, now: NaiveDateTime, minutes: i64) -> Reminder {
    let mut r = r.clone();
    r.snoozed_until = Some(now + Duration::minutes(minutes));
    r.done = false;
    r
}

pub fn next_wakeup(list: &[Reminder]) -> Option<NaiveDateTime> {
    list.iter().filter_map(fire_time).min()
}

/// Fire everything due at `now`: returns the new list and the fired reminders with lateness.
pub fn fire_due(list: &[Reminder], now: NaiveDateTime) -> (Vec<Reminder>, Vec<(Reminder, bool)>) {
    let mut fired = Vec::new();
    let next = list
        .iter()
        .map(|r| {
            if is_due(r, now) {
                let late = fire_time(r).is_some_and(|t| now - t > LATE_AFTER);
                fired.push((r.clone(), late));
                after_fire(r, now)
            } else {
                r.clone()
            }
        })
        .collect();
    (next, fired)
}

pub fn validate(r: &Reminder) -> Result<(), String> {
    let title = r.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err("invalid title".into());
    }
    if r.note.chars().count() > 1000 {
        return Err("note too long".into());
    }
    Ok(())
}

pub struct Reminders {
    path: PathBuf,
    list: Mutex<Vec<Reminder>>,
    wake: Notify,
    #[cfg(windows)]
    toasts: toast::Toasts,
}

impl Reminders {
    pub fn load(path: PathBuf) -> Self {
        let list = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<serde_json::Value>>(&b).ok())
            .map(|items| {
                // Tolerant: a single bad entry must not wipe the others.
                items
                    .into_iter()
                    .filter_map(|v| serde_json::from_value::<Reminder>(v).ok())
                    .collect()
            })
            .unwrap_or_default();
        Self {
            path,
            list: Mutex::new(list),
            wake: Notify::new(),
            #[cfg(windows)]
            toasts: toast::Toasts::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Reminder>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn list(&self) -> Vec<Reminder> {
        let mut l = self.lock().clone();
        l.sort_by_key(|r| (r.done, fire_time(r)));
        l
    }

    fn save(&self, list: &[Reminder]) {
        match serde_json::to_vec_pretty(list) {
            Ok(bytes) => {
                if let Err(e) = write_atomic(&self.path, &bytes) {
                    log::error!("saving reminders failed: {e}");
                }
            }
            Err(e) => log::error!("serializing reminders failed: {e}"),
        }
    }

    /// Apply `f` to the list, persist, notify the webviews and wake the scheduler.
    fn mutate<T>(&self, app: &AppHandle, f: impl FnOnce(&mut Vec<Reminder>) -> T) -> T {
        let (out, snapshot) = {
            let mut l = self.lock();
            let out = f(&mut l);
            (out, l.clone())
        };
        self.save(&snapshot);
        let _ = app.emit(EV_CHANGED, self.list());
        self.wake.notify_one();
        out
    }
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// The scheduler: sleeps until the next reminder (at most a minute), fires what is due.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let svc = app.state::<Reminders>();
            let t = now();
            let fired = svc.mutate_if_due(&app, t);
            for (r, late) in fired {
                announce(&app, &r, late);
            }
            let wait = next_wakeup(&svc.lock())
                .map(|next| (next - now()).to_std().unwrap_or_default())
                .unwrap_or(MAX_SLEEP)
                .min(MAX_SLEEP);
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = svc.wake.notified() => {}
            }
        }
    });
}

impl Reminders {
    fn mutate_if_due(&self, app: &AppHandle, t: NaiveDateTime) -> Vec<(Reminder, bool)> {
        let any_due = self.lock().iter().any(|r| is_due(r, t));
        if !any_due {
            return Vec::new();
        }
        self.mutate(app, |l| {
            let (next, fired) = fire_due(l, t);
            *l = next;
            fired
        })
    }
}

fn announce(app: &AppHandle, r: &Reminder, late: bool) {
    let _ = app.emit(EV_DUE, r);
    let fmt = |t: NaiveDateTime| t.format("%H:%M").to_string();
    let mut body = if late {
        format!("Rappel manqué de {}", fmt(fire_time(r).unwrap_or(r.due)))
    } else {
        format!("Rappel de {}", fmt(r.snoozed_until.unwrap_or(r.due)))
    };
    if !r.note.trim().is_empty() {
        body = format!("{body} · {}", r.note.trim());
    }
    #[cfg(windows)]
    {
        let svc = app.state::<Reminders>();
        match svc.toasts.show(app, r, &body) {
            Ok(()) => return,
            Err(e) => {
                log::warn!("native toast failed, falling back to the notification plugin: {e}")
            }
        }
    }
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app
        .notification()
        .builder()
        .title(&r.title)
        .body(&body)
        .show()
    {
        log::error!("notification failed: {e}");
    }
}

/// Handle a toast button: "snooze:<id>:<minutes>" or "dismiss:<id>".
pub fn handle_toast_action(app: &AppHandle, args: &str) {
    let mut parts = args.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("snooze"), Some(id), Some(min)) => {
            if let Ok(m) = min.parse::<i64>() {
                let _ = snooze_by_id(app, id, m);
            }
        }
        (Some("dismiss"), Some(id), _) => acknowledge(app, id),
        (Some("open"), _, _) => {
            let _ = crate::wm::open_manager(app, Some("widgets"), None);
        }
        _ => {}
    }
}

fn snooze_by_id(app: &AppHandle, id: &str, minutes: i64) -> Result<(), String> {
    if !(1..=24 * 60).contains(&minutes) {
        return Err("invalid snooze".into());
    }
    let svc = app.state::<Reminders>();
    let t = now();
    svc.mutate(app, |l| match l.iter_mut().find(|r| r.id == id) {
        Some(r) => {
            *r = snooze(r, t, minutes);
            Ok(())
        }
        None => Err("unknown reminder".to_string()),
    })?;
    acknowledge(app, id);
    Ok(())
}

/// A fired reminder was handled (OK or snooze), from a toast or from a widget: close its
/// toast if still shown and tell every reminders widget to drop its banner.
fn acknowledge(app: &AppHandle, id: &str) {
    #[cfg(windows)]
    app.state::<Reminders>().toasts.hide(id);
    let _ = app.emit("reminder://dismissed", id);
}

#[tauri::command]
pub fn reminders_list(svc: tauri::State<'_, Reminders>) -> Vec<Reminder> {
    svc.list()
}

#[tauri::command]
pub fn reminders_upsert(app: AppHandle, mut reminder: Reminder) -> Result<Reminder, String> {
    validate(&reminder)?;
    reminder.title = reminder.title.trim().to_string();
    if reminder.id.is_empty() {
        reminder.id = state::new_id();
    }
    // Editing reschedules: clear runtime state so the new time is honoured.
    reminder.snoozed_until = None;
    reminder.done = false;
    let svc = app.state::<Reminders>();
    let saved = reminder.clone();
    svc.mutate(&app, |l| match l.iter_mut().find(|r| r.id == reminder.id) {
        Some(r) => *r = reminder,
        None => l.push(reminder),
    });
    Ok(saved)
}

#[tauri::command]
pub fn reminders_delete(app: AppHandle, id: String) {
    let svc = app.state::<Reminders>();
    svc.mutate(&app, |l| l.retain(|r| r.id != id));
}

#[tauri::command]
pub fn reminders_dismiss(app: AppHandle, id: String) {
    acknowledge(&app, &id);
}

#[tauri::command]
pub fn reminders_snooze(app: AppHandle, id: String, minutes: i64) -> Result<(), String> {
    snooze_by_id(&app, &id, minutes)
}

#[cfg(windows)]
mod toast {
    use super::*;
    use windows::core::{Interface, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{
        ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
    };

    /// Toasts are kept alive so their Activated handlers stay registered.
    #[derive(Default)]
    pub struct Toasts(Mutex<std::collections::HashMap<String, ToastNotification>>);

    fn escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    impl Toasts {
        pub fn show(&self, app: &AppHandle, r: &Reminder, body: &str) -> windows::core::Result<()> {
            let id = escape(&r.id);
            let xml = format!(
                r#"<toast scenario="reminder" launch="open">
  <visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual>
  <actions>
    <action content="Reporter 5 min" arguments="snooze:{id}:5" activationType="foreground"/>
    <action content="Reporter 10 min" arguments="snooze:{id}:10" activationType="foreground"/>
    <action content="OK" arguments="dismiss:{id}" activationType="foreground"/>
  </actions>
  <audio src="ms-winsoundevent:Notification.Reminder"/>
</toast>"#,
                title = escape(&r.title),
                body = escape(body),
            );
            let doc = XmlDocument::new()?;
            doc.LoadXml(&HSTRING::from(xml))?;
            let toast = ToastNotification::CreateToastNotification(&doc)?;
            let handle = app.clone();
            toast.Activated(&TypedEventHandler::new(
                move |_, args: windows::core::Ref<windows::core::IInspectable>| {
                    if let Some(args) = args.as_ref() {
                        let args: ToastActivatedEventArgs = args.cast()?;
                        let a = args.Arguments()?.to_string_lossy();
                        super::handle_toast_action(&handle, &a);
                    }
                    Ok(())
                },
            ))?;
            let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
                crate::platform::AUMID,
            ))?;
            notifier.Show(&toast)?;
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(r.id.clone(), toast);
            Ok(())
        }
    }

    impl Toasts {
        /// Remove a reminder's toast from screen and Action Center, if we still hold it.
        pub fn hide(&self, id: &str) {
            let toast = self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
            let Some(toast) = toast else { return };
            let hidden = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
                crate::platform::AUMID,
            ))
            .and_then(|n| n.Hide(&toast));
            if let Err(e) = hidden {
                log::debug!("toast hide: {e}");
            }
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn escapes_xml() {
            assert_eq!(
                super::escape(r#"<a & "b">"#),
                "&lt;a &amp; &quot;b&quot;&gt;"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    fn rem(due: &str, recurrence: Recurrence) -> Reminder {
        Reminder {
            id: "r1".into(),
            title: "Médicament".into(),
            note: String::new(),
            due: at(due),
            recurrence,
            snoozed_until: None,
            done: false,
            last_fired: None,
        }
    }

    #[test]
    fn one_shot_fires_once() {
        let r = rem("2026-12-12 08:00", Recurrence::None);
        assert!(!is_due(&r, at("2026-12-12 07:59")));
        assert!(is_due(&r, at("2026-12-12 08:00")));
        let fired = after_fire(&r, at("2026-12-12 08:00"));
        assert!(fired.done);
        assert_eq!(fire_time(&fired), None);
        assert!(!is_due(&fired, at("2027-01-01 00:00")));
    }

    #[test]
    fn daily_advances_to_next_day_same_time() {
        let r = rem("2026-12-12 08:00", Recurrence::Daily);
        let fired = after_fire(&r, at("2026-12-12 08:00"));
        assert!(!fired.done);
        assert_eq!(fired.due, at("2026-12-13 08:00"));
    }

    #[test]
    fn weekly_advances_by_seven_days() {
        let r = rem("2026-12-12 18:30", Recurrence::Weekly);
        assert_eq!(
            after_fire(&r, at("2026-12-12 18:31")).due,
            at("2026-12-19 18:30")
        );
    }

    #[test]
    fn missed_occurrences_collapse_into_one() {
        // App closed for 10 days: fire once, then schedule the next future occurrence.
        let r = rem("2026-12-01 08:00", Recurrence::Daily);
        let now = at("2026-12-11 09:00");
        let (next, fired) = fire_due(std::slice::from_ref(&r), now);
        assert_eq!(fired.len(), 1);
        assert!(fired[0].1, "should be reported as late");
        assert_eq!(next[0].due, at("2026-12-12 08:00"));

        let weekly = rem("2026-01-05 10:00", Recurrence::Weekly); // a Monday
        assert_eq!(
            after_fire(&weekly, at("2026-12-09 12:00")).due,
            at("2026-12-14 10:00")
        );
    }

    #[test]
    fn wall_clock_survives_dst() {
        // Europe switches to summer time on 2026-03-29: 08:00 stays 08:00.
        let r = rem("2026-03-28 08:00", Recurrence::Daily);
        assert_eq!(
            after_fire(&r, at("2026-03-28 08:00")).due,
            at("2026-03-29 08:00")
        );
    }

    #[test]
    fn snooze_overrides_and_then_resumes_schedule() {
        let r = rem("2026-12-12 08:00", Recurrence::Daily);
        let fired = after_fire(&r, at("2026-12-12 08:00"));
        let snoozed = snooze(&fired, at("2026-12-12 08:01"), 5);
        assert_eq!(fire_time(&snoozed), Some(at("2026-12-12 08:06")));
        let refired = after_fire(&snoozed, at("2026-12-12 08:06"));
        assert_eq!(refired.snoozed_until, None);
        assert_eq!(refired.due, at("2026-12-13 08:00"));

        // Snoozing a finished one-shot re-arms it once.
        let one = after_fire(
            &rem("2026-12-12 08:00", Recurrence::None),
            at("2026-12-12 08:00"),
        );
        let again = snooze(&one, at("2026-12-12 08:00"), 10);
        assert!(!again.done);
        assert!(after_fire(&again, at("2026-12-12 08:10")).done);
    }

    #[test]
    fn next_wakeup_is_the_earliest_pending() {
        let mut a = rem("2026-12-12 10:00", Recurrence::None);
        a.id = "a".into();
        let mut b = rem("2026-12-12 09:00", Recurrence::None);
        b.done = true;
        let mut c = rem("2026-12-13 09:00", Recurrence::None);
        c.snoozed_until = Some(at("2026-12-12 09:30"));
        assert_eq!(next_wakeup(&[a, b, c]), Some(at("2026-12-12 09:30")));
        assert_eq!(next_wakeup(&[]), None);
    }

    #[test]
    fn on_time_firing_is_not_late() {
        let r = rem("2026-12-12 08:00", Recurrence::None);
        let (_, fired) = fire_due(&[r], at("2026-12-12 08:00"));
        assert!(!fired[0].1);
    }

    #[test]
    fn validation() {
        let mut r = rem("2026-12-12 08:00", Recurrence::None);
        assert!(validate(&r).is_ok());
        r.title = "   ".into();
        assert!(validate(&r).is_err());
        r.title = "x".repeat(201);
        assert!(validate(&r).is_err());
    }

    #[test]
    fn persistence_survives_restart_and_skips_bad_entries() {
        let dir = std::env::temp_dir().join(format!("dw-rem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("reminders.json");
        let good = rem("2026-12-12 08:00", Recurrence::Weekly);
        let doc = serde_json::json!([good, { "id": "bad", "title": 3 }]);
        std::fs::write(&path, doc.to_string()).unwrap();
        let loaded = Reminders::load(path.clone());
        assert_eq!(loaded.list(), vec![good.clone()]);
        loaded.save(std::slice::from_ref(&good));
        assert_eq!(Reminders::load(path).list(), vec![good]);
    }

    #[test]
    fn json_format_is_wall_clock() {
        let r = rem("2026-12-12 08:00", Recurrence::Daily);
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["due"], "2026-12-12T08:00:00");
        assert_eq!(v["recurrence"], "daily");
        let back: Reminder = serde_json::from_value(v).unwrap();
        assert_eq!(back, r);
    }
}
