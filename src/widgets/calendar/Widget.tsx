import { useEffect, useMemo, useState } from "preact/hooks";
import { useToday } from "../../core/hooks";
import { isoWeek, monthGrid, sameDay } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import type manifest from "./manifest";
import "./style.css";

const WEEKDAYS = ["L", "M", "M", "J", "V", "S", "D"];
const monthFmt = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const dayFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "long" });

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

  return (
    <div class={`calendar ${settings.weekNumbers ? "with-weeks" : ""}`}>
      <aside class="today-panel">
        <span class="weekday">{dayFmt.format(today)}</span>
        <span class="day-number">{today.getDate()}</span>
        <span class="muted">Semaine {week}</span>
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
              ...row.map(({ date, inMonth }, i) => (
                <span
                  key={date.toDateString()}
                  role="gridcell"
                  class={[
                    "day",
                    inMonth ? "" : "out",
                    i >= 5 && settings.highlightWeekend ? "weekend" : "",
                    sameDay(date, today) ? "today" : "",
                  ].join(" ")}
                >
                  {date.getDate()}
                </span>
              )),
            ];
          })}
        </div>
      </div>
    </div>
  );
}
