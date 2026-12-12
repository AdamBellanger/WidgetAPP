import { useMemo } from "preact/hooks";
import { useClock } from "../../core/hooks";
import type { SettingsOf } from "../../core/schema";
import type { WidgetProps } from "../../core/widget";
import manifest, { zoneLabel } from "./manifest";
import "./style.css";

type Settings = SettingsOf<typeof manifest.settings>;

interface Parts {
  h: number;
  m: number;
  s: number;
  weekday: string;
  date: string;
  /** Day offset relative to the local date (-1, 0, +1). */
  dayOffset: number;
}

function useParts(now: Date, zone: string): Parts {
  const fmt = useMemo(
    () =>
      new Intl.DateTimeFormat("fr-FR", {
        timeZone: zone === "local" ? undefined : zone,
        hour: "numeric",
        minute: "numeric",
        second: "numeric",
        hourCycle: "h23",
        weekday: "long",
        day: "numeric",
        month: "long",
        year: "numeric",
      }),
    [zone],
  );
  const parts = fmt.formatToParts(now);
  const get = (t: Intl.DateTimeFormatPartTypes) => parts.find((p) => p.type === t)?.value ?? "";
  const zoned = new Date(Number(get("year")), monthIndex(now, zone), Number(get("day")));
  const local = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return {
    h: Number(get("hour")),
    m: Number(get("minute")),
    s: Number(get("second")),
    weekday: get("weekday"),
    date: `${get("day")} ${get("month")}`,
    dayOffset: Math.round((zoned.getTime() - local.getTime()) / 86_400_000),
  };
}

function monthIndex(now: Date, zone: string): number {
  const m = new Intl.DateTimeFormat("en-US", {
    timeZone: zone === "local" ? undefined : zone,
    month: "numeric",
  }).format(now);
  return Number(m) - 1;
}

const OFFSET_LABEL: Record<string, string> = { "-1": "Hier", "0": "Aujourd'hui", "1": "Demain" };

function Analog({ p, s, label }: { p: Parts; s: Settings; label: string }) {
  const hourDeg = ((p.h % 12) + p.m / 60) * 30;
  const minDeg = (p.m + (s.seconds ? p.s / 60 : 0)) * 6;
  const secDeg = p.s * 6;
  const night = p.h < 6 || p.h >= 20;
  return (
    <div class={`clock-analog ${night ? "night" : ""}`}>
      <svg viewBox="0 0 200 200" role="img" aria-label={`${p.h}:${String(p.m).padStart(2, "0")}`}>
        <circle class="face" cx="100" cy="100" r="96" />
        {Array.from({ length: 60 }, (_, i) => (
          <line
            key={i}
            class={i % 5 === 0 ? "tick major" : "tick"}
            x1="100"
            y1={i % 5 === 0 ? 10 : 11}
            x2="100"
            y2={i % 5 === 0 ? 18 : 14}
            transform={`rotate(${i * 6} 100 100)`}
          />
        ))}
        {Array.from({ length: 12 }, (_, i) => {
          const n = i + 1;
          const a = (n * 30 * Math.PI) / 180;
          return (
            <text key={n} class="num" x={100 + Math.sin(a) * 66} y={100 - Math.cos(a) * 66}>
              {n}
            </text>
          );
        })}
        {label && (
          <text class="zone" x="100" y="136">
            {label}
          </text>
        )}
        <line class="hand hour" x1="100" y1="106" x2="100" y2="56" transform={`rotate(${hourDeg} 100 100)`} />
        <line class="hand minute" x1="100" y1="108" x2="100" y2="28" transform={`rotate(${minDeg} 100 100)`} />
        <circle class="pivot" cx="100" cy="100" r="4" />
        {s.seconds && (
          <g transform={`rotate(${secDeg} 100 100)`}>
            <line class="hand second" x1="100" y1="118" x2="100" y2="22" />
            <circle class="pivot-second" cx="100" cy="100" r="2.6" />
          </g>
        )}
      </svg>
    </div>
  );
}

function Digital({ p, s, label }: { p: Parts; s: Settings; label: string }) {
  const h = s.hour12 ? p.h % 12 || 12 : p.h;
  const hh = s.hour12 ? String(h) : String(h).padStart(2, "0");
  const mm = String(p.m).padStart(2, "0");
  return (
    <div class="clock-digital">
      {label && <div class="label">{label}</div>}
      <div class="time">
        {hh}
        <span class="colon">:</span>
        {mm}
        {s.seconds && <span class="sec">{String(p.s).padStart(2, "0")}</span>}
        {s.hour12 && <span class="ampm">{p.h < 12 ? "AM" : "PM"}</span>}
      </div>
      {s.showDate && (
        <div class="date">
          {p.weekday} {p.date}
        </div>
      )}
    </div>
  );
}

export default function Clock({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const now = useClock(settings.seconds ? "second" : "minute", active);
  const p = useParts(now, settings.timeZone);
  const remote = settings.timeZone !== "local";
  const label = remote
    ? `${zoneLabel(settings.timeZone)}${p.dayOffset !== 0 ? ` · ${OFFSET_LABEL[String(p.dayOffset)] ?? ""}` : ""}`
    : "";
  return (
    <div class="clock">
      {settings.mode === "analog" ? (
        <Analog p={p} s={settings} label={label} />
      ) : (
        <Digital p={p} s={settings} label={label} />
      )}
      {settings.mode === "analog" && settings.showDate && (
        <div class="clock-date-chip">
          {p.weekday.slice(0, 3)}. {p.date.split(" ")[0]}
        </div>
      )}
    </div>
  );
}
