import { useState } from "preact/hooks";
import { usePolling } from "../../core/hooks";
import type { WidgetProps } from "../../core/widget";
import { getWeather, type WeatherResponse } from "./api";
import { describe, errorMessage } from "./codes";
import type manifest from "./manifest";
import "./style.css";

const REFRESH_MS = 15 * 60 * 1000;
const hourFmt = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit" });
const dayFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "short" });
const timeFmt = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });

const deg = (v: number) => `${Math.round(v)}°`;

/** Open-Meteo returns local wall-clock times without offset: parse them as local fields. */
function wallClock(s: string): Date {
  const [d = "", t = "00:00"] = s.split("T");
  const [y = 0, m = 1, day = 1] = d.split("-").map(Number);
  const [h = 0, min = 0] = t.split(":").map(Number);
  return new Date(y, m - 1, day, h, min);
}

export default function Weather({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [data, setData] = useState<WeatherResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const query = `${settings.here}|${settings.city}|${settings.unit}`;

  usePolling(
    () => {
      getWeather(settings.city, settings.unit, settings.here).then(
        (r) => {
          setData(r);
          setError(null);
        },
        (e: unknown) => {
          setError(typeof e === "string" ? e : "unknown");
          if (typeof e === "string" && e === "not_found") setData(null);
        },
      );
    },
    REFRESH_MS,
    active,
    query,
  );

  if (!data) {
    return (
      <div class="weather empty">
        <span class="emoji">🌡️</span>
        <span>{error ? errorMessage(error) : "Chargement…"}</span>
      </div>
    );
  }

  const { report, stale, fetchedAt } = data;
  const now = describe(report.current.code, report.current.isDay);
  const today = report.daily[0];
  const sky = settings.sky ? `sky-${now.sky} ${report.current.isDay ? "day" : "night"}` : "";

  return (
    <div class={`weather ${sky}`}>
      <div class="now">
        <div class="place">
          <span class="city">
            {data.here && (
              <span class="here" title="Ma position" aria-label="Ma position">
                {"\uE81D"}
              </span>
            )}
            {report.place.name}
          </span>
          {stale && (
            <span class="stale" title={`Dernière mise à jour à ${timeFmt.format(fetchedAt)}`}>
              <span class="icon">{""}</span> hors ligne · {timeFmt.format(fetchedAt)}
            </span>
          )}
        </div>
        <div class="temp-row">
          <span class="temp">{deg(report.current.temperature)}</span>
          <span class="emoji big" role="img" aria-label={now.label}>
            {now.emoji}
          </span>
        </div>
        <div class="label">{now.label}</div>
        <div class="details">
          {today && (
            <span>
              H : {deg(today.max)} B : {deg(today.min)}
            </span>
          )}
          <span class="extra">Ressenti {deg(report.current.apparent)}</span>
        </div>
      </div>

      <ol class="hourly">
        {report.hourly.slice(0, 6).map((h, i) => {
          const d = describe(h.code);
          return (
            <li key={h.time}>
              <span class="muted">{i === 0 ? "Maint." : hourFmt.format(wallClock(h.time))}</span>
              <span class="emoji" role="img" aria-label={d.label}>
                {d.emoji}
              </span>
              <span>{deg(h.temperature)}</span>
            </li>
          );
        })}
      </ol>

      <ol class="daily">
        {report.daily.slice(1, 6).map((d) => {
          const info = describe(d.code);
          return (
            <li key={d.date}>
              <span class="day">{dayFmt.format(wallClock(d.date))}</span>
              <span class="emoji" role="img" aria-label={info.label}>
                {info.emoji}
              </span>
              <span class="rain">
                {d.precipitation !== null && d.precipitation >= 30 ? `${d.precipitation} %` : ""}
              </span>
              <span class="muted">{deg(d.min)}</span>
              <span>{deg(d.max)}</span>
            </li>
          );
        })}
      </ol>
    </div>
  );
}
