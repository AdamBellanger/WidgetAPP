import { useState } from "preact/hooks";
import { usePolling } from "../../core/hooks";
import { formatBytes, formatRate, percent } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import { pickDisk, systemSnapshot, type Snapshot } from "./api";
import type manifest from "./manifest";
import "./style.css";

type Level = "" | "warn" | "crit";

/** Usage gauges warn when high. */
const usageLevel = (v: number): Level => (v >= 90 ? "crit" : v >= 75 ? "warn" : "");
/** Battery warns when low, not when full. */
const batteryLevel = (v: number, charging: boolean): Level =>
  charging ? "" : v <= 10 ? "crit" : v <= 20 ? "warn" : "";

function Ring({ value, label, detail, level }: { value: number; label: string; detail: string; level?: Level }) {
  const r = 26;
  const c = 2 * Math.PI * r;
  level ??= usageLevel(value);
  return (
    <figure class={`ring ${level}`} title={detail}>
      <svg viewBox="0 0 64 64">
        <circle class="track" cx="32" cy="32" r={r} />
        <circle
          class="bar"
          cx="32"
          cy="32"
          r={r}
          stroke-dasharray={`${(c * value) / 100} ${c}`}
          transform="rotate(-90 32 32)"
        />
        <text x="32" y="33">
          {value}
          <tspan class="pct">%</tspan>
        </text>
      </svg>
      <figcaption>{label}</figcaption>
    </figure>
  );
}

export default function SystemWidget({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [error, setError] = useState(false);

  usePolling(
    () => {
      systemSnapshot().then(
        (s) => {
          setSnap(s);
          setError(false);
        },
        () => setError(true),
      );
    },
    Number(settings.interval),
    active,
  );

  if (error && !snap) return <div class="widget-empty">Mesures système indisponibles</div>;
  if (!snap) return null;

  const disk = pickDisk(snap.disks, settings.disk);
  const diskUsed = disk ? disk.total - disk.available : 0;
  const bat = snap.battery;

  return (
    <div class="system">
      <div class="rings">
        <Ring value={Math.round(snap.cpu)} label="CPU" detail={`${snap.cpuCount} cœurs logiques`} />
        <Ring
          value={percent(snap.memUsed, snap.memTotal)}
          label="RAM"
          detail={`${formatBytes(snap.memUsed)} / ${formatBytes(snap.memTotal)}`}
        />
        {disk && (
          <Ring
            value={percent(diskUsed, disk.total)}
            label={disk.mount.replace(/\\$/, "") || "Disque"}
            detail={`${formatBytes(disk.available)} libres sur ${formatBytes(disk.total)}`}
          />
        )}
        {bat && (
          <Ring
            value={bat.percent}
            level={batteryLevel(bat.percent, bat.charging)}
            label={bat.charging ? "Charge" : "Batterie"}
            detail={bat.plugged ? "Sur secteur" : "Sur batterie"}
          />
        )}
      </div>
      {settings.network && (
        <div class="net">
          <span title="Réception">
            <span class="icon">{"\uE896"}</span> {formatRate(snap.netRx)}
          </span>
          <span title="Envoi">
            <span class="icon">{"\uE898"}</span> {formatRate(snap.netTx)}
          </span>
        </div>
      )}
    </div>
  );
}
