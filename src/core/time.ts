/** Time and formatting helpers. Pure functions, unit-tested in time.test.ts. */

/** Milliseconds until the next multiple of `periodMs` since the epoch (second/minute aligned). */
export function msUntilNext(nowMs: number, periodMs: number): number {
  const rest = periodMs - (nowMs % periodMs);
  return rest === 0 ? periodMs : rest;
}

/**
 * Milliseconds until the next local minute boundary (correct for time zones whose offset is
 * not a whole number of minutes, which epoch-aligned modulo would get wrong).
 */
export function msUntilNextLocalMinute(now: Date): number {
  const next = new Date(now.getTime());
  next.setSeconds(60, 0);
  return next.getTime() - now.getTime();
}

/** Milliseconds until the next local midnight (DST-safe: computed from calendar fields). */
export function msUntilMidnight(now: Date): number {
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 0, 0, 0, 0);
  return next.getTime() - now.getTime();
}

/** ISO-8601 week number and week-year. */
export function isoWeek(d: Date): { year: number; week: number } {
  const date = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const day = date.getUTCDay() || 7;
  date.setUTCDate(date.getUTCDate() + 4 - day);
  const yearStart = Date.UTC(date.getUTCFullYear(), 0, 1);
  const week = Math.ceil(((date.getTime() - yearStart) / 86_400_000 + 1) / 7);
  return { year: date.getUTCFullYear(), week };
}

export interface CalendarDay {
  date: Date;
  inMonth: boolean;
}

/** 6x7 grid of days for a month, weeks starting on Monday. */
export function monthGrid(year: number, month: number): CalendarDay[][] {
  const first = new Date(year, month, 1);
  const offset = (first.getDay() + 6) % 7;
  const weeks: CalendarDay[][] = [];
  for (let w = 0; w < 6; w++) {
    const row: CalendarDay[] = [];
    for (let d = 0; d < 7; d++) {
      const date = new Date(year, month, 1 - offset + w * 7 + d);
      row.push({ date, inMonth: date.getMonth() === month });
    }
    weeks.push(row);
  }
  return weeks;
}

export function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

/** "3:07" or "1:02:03". */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

const UNITS = ["o", "Ko", "Mo", "Go", "To"];

/** French binary size formatting: 1536 -> "1,5 Ko". */
export function formatBytes(bytes: number, digits = 1): string {
  let v = Math.max(0, bytes);
  let i = 0;
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024;
    i++;
  }
  const n = i === 0 ? String(Math.round(v)) : v.toFixed(v >= 100 ? 0 : digits).replace(".", ",");
  return `${n} ${UNITS[i]}`;
}

export function formatRate(bytesPerSecond: number): string {
  return `${formatBytes(bytesPerSecond)}/s`;
}

/** Clamp to [0, 100] and round, for gauges. */
export function percent(part: number, total: number): number {
  if (!(total > 0)) return 0;
  return Math.min(100, Math.max(0, Math.round((part / total) * 100)));
}

/** "2024-03-05T08:30" for <input type="datetime-local"> from a Date (local time). */
export function toLocalInput(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** Parse "YYYY-MM-DDTHH:MM[:SS]" as local time. Returns null when invalid. */
export function fromLocalInput(s: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/.exec(s);
  if (!m) return null;
  const n = (i: number) => Number(m[i] ?? 0);
  const [y, mo, d] = [n(1), n(2), n(3)];
  const date = new Date(y, mo - 1, d, n(4), n(5), n(6));
  return date.getMonth() === mo - 1 && date.getDate() === d ? date : null;
}
