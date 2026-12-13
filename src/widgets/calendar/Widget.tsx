import { useEffect, useMemo, useState } from "preact/hooks";
import { subscribe } from "../../core/api";
import { useToday } from "../../core/hooks";
import { isoWeek, monthGrid, sameDay } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import { eventRange, getCalendar, onDay, upcoming, type CalEvent, type CalendarState } from "./api";
import type manifest from "./manifest";
import "./style.css";

const WEEKDAYS = ["L", "M", "M", "J", "V", "S", "D"];
const monthFmt = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const dayFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "long" });
const timeFmt = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });
const shortDayFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "numeric" });

/** "14:00", "demain · 9:30", "mar. 15 · Journée". */
function when(e: CalEvent, today: Date): string {
  const [start] = eventRange(e);
  const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  const time = e.allDay ? "Journée" : timeFmt.format(start);
  if (onDay(e, today) && (e.allDay || start >= new Date(today.toDateString()))) return time;
  if (sameDay(start, tomorrow)) return `demain · ${time}`;
  return `${shortDayFmt.format(start)} · ${time}`;
}

function EventLine({ e, today }: { e: CalEvent; today: Date }) {
  return (
    <li class="event" title={[e.title, e.location, e.calendar].filter(Boolean).join(" · ")}>
      <span class="dot" ref={(el) => el?.style.setProperty("background", e.color ?? "var(--accent)")} />
      <span class="when">{when(e, today)}</span>
      <span class="what">{e.title}</span>
    </li>
  );
}

export default function Calendar({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const today = useToday(active);
  const [offset, setOffset] = useState(0);

  // Snap back to the current month when the day changes.
  const todayKey = today.toDateString();
  useEffect(() => setOffset(0), [todayKey]);

  const shown = new Date(today.getFullYear(), today.getMonth() + offset, 1);
  const year = shown.getFullYear();
  const month = shown.getMonth();
  const weeks = useMemo(() => monthGrid(year, month), [year, month]);
  const week = isoWeek(today).week;

  const [cal, setCal] = useState<CalendarState | null>(null);
  useEffect(() => {
    if (!settings.showEvents) return;
    const off = subscribe("calendar://changed", setCal);
    void getCalendar().then(setCal);
    return off;
  }, [settings.showEvents]);
  const events = settings.showEvents ? (cal?.events ?? []) : [];
  // Re-evaluated with `today` (each minute while visible is not needed: the day is enough).
  const next = upcoming(events, new Date(), 3);

  return (
    <div class={`calendar ${settings.weekNumbers ? "with-weeks" : ""}`}>
      <aside class="today-panel">
        <span class="weekday">{dayFmt.format(today)}</span>
        <span class="day-number">{today.getDate()}</span>
        <span class="muted">Semaine {week}</span>
        {next.length > 0 && (
          <ul class="events">
            {next.map((e) => (
              <EventLine key={`${e.uid}${e.start}`} e={e} today={today} />
            ))}
          </ul>
        )}
      </aside>
      <div class="month">
        <header>
          <button class="title" title="Revenir à aujourd'hui" onClick={() => setOffset(0)}>
            {monthFmt.format(shown)}
          </button>
          <div class="nav">
            <button class="btn-icon" title="Mois précédent" onClick={() => setOffset((o) => o - 1)}>
              {""}
            </button>
            <button class="btn-icon" title="Mois suivant" onClick={() => setOffset((o) => o + 1)}>
              {""}
            </button>
          </div>
        </header>
        <div class="grid" role="grid">
          {settings.weekNumbers && <span class="wk head">S</span>}
          {WEEKDAYS.map((d, i) => (
            <span key={i} class={`head ${i >= 5 && settings.highlightWeekend ? "weekend" : ""}`}>
              {d}
            </span>
          ))}
          {weeks.map((row) => {
            const monday = row[0]?.date ?? shown;
            return [
              settings.weekNumbers && (
                <span key={`w${monday.toDateString()}`} class="wk">
                  {isoWeek(monday).week}
                </span>
              ),
              ...row.map(({ date, inMonth }, i) => {
                const first = events.find((e) => onDay(e, date));
                return (
                  <span
                    key={date.toDateString()}
                    role="gridcell"
                    class={[
                      "day",
                      inMonth ? "" : "out",
                      i >= 5 && settings.highlightWeekend ? "weekend" : "",
                      sameDay(date, today) ? "today" : "",
                      first ? "busy" : "",
                    ].join(" ")}
                    title={
                      first
                        ? events
                            .filter((e) => onDay(e, date))
                            .map((e) => e.title)
                            .join("\n")
                        : undefined
                    }
                    ref={(el) => el?.style.setProperty("--event-color", first?.color ?? "var(--accent)")}
                  >
                    {date.getDate()}
                  </span>
                );
              }),
            ];
          })}
        </div>
        {next[0] && (
          <ul class="events next">
            <EventLine e={next[0]} today={today} />
          </ul>
        )}
      </div>
    </div>
  );
}
