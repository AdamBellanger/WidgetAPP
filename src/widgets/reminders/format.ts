import { fromLocalInput, sameDay, toLocalInput } from "../../core/time";
import type { Recurrence, Reminder } from "./api";

const time = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });
const weekday = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "numeric", month: "short" });
const full = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric" });

/** Wall-clock string from Rust ("…T08:00:00") to a local Date. */
export function parseWallClock(s: string): Date | null {
  return fromLocalInput(s.slice(0, 19));
}

/** Local Date to the wall-clock string Rust expects (with seconds). */
export function toWallClock(d: Date): string {
  return `${toLocalInput(d)}:00`;
}

export function nextFire(r: Reminder): Date | null {
  return parseWallClock(r.snoozedUntil ?? r.due);
}

/** "Aujourd'hui 14:30", "Demain 08:00", "lun. 15 déc. 08:00", "3 janv. 2027 09:00". */
export function whenLabel(d: Date, now: Date): string {
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const t = time.format(d);
  if (sameDay(d, now)) return `Aujourd'hui ${t}`;
  if (sameDay(d, tomorrow)) return `Demain ${t}`;
  if (sameDay(d, yesterday)) return `Hier ${t}`;
  const inAWeek = Math.abs(d.getTime() - now.getTime()) < 6 * 86_400_000;
  return `${inAWeek || d.getFullYear() === now.getFullYear() ? weekday.format(d) : full.format(d)} ${t}`;
}

export const RECURRENCE_LABEL: Record<Recurrence, string> = {
  none: "Une fois",
  daily: "Chaque jour",
  weekly: "Chaque semaine",
};

/** Default time for a new reminder: next quarter hour, at least 30 minutes from now. */
export function defaultDue(now: Date): Date {
  const d = new Date(now.getTime() + 30 * 60_000);
  d.setSeconds(0, 0);
  d.setMinutes(Math.ceil(d.getMinutes() / 15) * 15);
  return d;
}
