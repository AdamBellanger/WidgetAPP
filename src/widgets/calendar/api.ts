import { invoke } from "@tauri-apps/api/core";

/** One occurrence of an iCloud event. All-day: "YYYY-MM-DD"; timed: RFC 3339 (UTC). */
export interface CalEvent {
  uid: string;
  title: string;
  location: string | null;
  allDay: boolean;
  start: string;
  end: string;
  calendar: string;
  color: string | null;
}

export interface CalendarState {
  account: string | null;
  calendars: { name: string; color: string | null }[];
  events: CalEvent[];
  lastSyncMs: number | null;
  error: "auth" | "offline" | "server" | null;
  syncing: boolean;
}

declare module "../../core/api" {
  interface AppEvents {
    "calendar://changed": CalendarState;
  }
}

export const getCalendar = () => invoke<CalendarState>("calendar_events");
export const syncCalendar = () => invoke<null>("calendar_sync");
export const connectICloud = (appleId: string, password: string) =>
  invoke<CalendarState>("icloud_connect", { appleId, password });
export const disconnectICloud = () => invoke<null>("icloud_disconnect");

export function syncErrorMessage(code: string): string {
  switch (code) {
    case "auth":
      return "Identifiant Apple ou mot de passe pour app refusé par iCloud.";
    case "offline":
      return "iCloud injoignable : vérifiez la connexion Internet.";
    case "invalid":
      return "Saisissez votre identifiant Apple (adresse e-mail) et un mot de passe pour app.";
    default:
      return "iCloud a renvoyé une erreur. Réessayez plus tard.";
  }
}

/** Local start and (exclusive) end of an event. All-day dates are local midnights. */
export function eventRange(e: CalEvent): [Date, Date] {
  const parse = (s: string) => {
    if (e.allDay) {
      const [y = 0, m = 1, d = 1] = s.split("-").map(Number);
      return new Date(y, m - 1, d);
    }
    return new Date(s);
  };
  return [parse(e.start), parse(e.end)];
}

/** Whether the event covers some part of the local day `day`. */
export function onDay(e: CalEvent, day: Date): boolean {
  const [start, end] = eventRange(e);
  const dayStart = new Date(day.getFullYear(), day.getMonth(), day.getDate());
  const dayEnd = new Date(dayStart.getFullYear(), dayStart.getMonth(), dayStart.getDate() + 1);
  if (start.getTime() === end.getTime()) return start >= dayStart && start < dayEnd;
  return start < dayEnd && end > dayStart;
}

/** Events still to come (or in progress) from `now`, soonest first. */
export function upcoming(events: CalEvent[], now: Date, max: number): CalEvent[] {
  return events
    .filter((e) => eventRange(e)[1] > now)
    .sort((a, b) => eventRange(a)[0].getTime() - eventRange(b)[0].getTime())
    .slice(0, max);
}
