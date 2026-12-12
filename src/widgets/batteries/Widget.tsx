import { useState } from "preact/hooks";
import { usePolling } from "../../core/hooks";
import type { WidgetProps } from "../../core/widget";
import { getBatteries, ICONS, levelOf, type Batteries } from "./api";
import type manifest from "./manifest";
import "./style.css";

/** Battery levels change slowly: a read every 30 s (only while visible) is plenty. */
const REFRESH_MS = 30_000;

interface Item {
  key: string;
  name: string;
  percent: number;
  icon: string;
  charging: boolean;
}

function Gauge({ item, showName }: { item: Item; showName: boolean }) {
  const r = 26;
  const c = 2 * Math.PI * r;
  const label = `${item.name} : ${item.percent} %${item.charging ? ", en charge" : ""}`;
  return (
    <figure class={`gauge ${levelOf(item.percent, item.charging)}`} title={label} aria-label={label}>
      <div class="dial">
        <svg viewBox="0 0 64 64" aria-hidden="true">
          <circle class="track" cx="32" cy="32" r={r} />
          <circle
            class="bar"
            cx="32"
            cy="32"
            r={r}
            stroke-dasharray={`${(c * item.percent) / 100} ${c}`}
            transform="rotate(-90 32 32)"
          />
        </svg>
        <span class="icon">{item.icon}</span>
        {item.charging && <span class="bolt">{"\uE945"}</span>}
      </div>
      <figcaption>
        <span class="pct">{item.percent} %</span>
        {showName && <span class="name">{item.name}</span>}
      </figcaption>
    </figure>
  );
}

export default function BatteriesWidget({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [data, setData] = useState<Batteries | null>(null);

  usePolling(
    () => {
      void getBatteries().then(setData, () => setData({ pc: null, devices: [] }));
    },
    REFRESH_MS,
    active,
  );

  if (!data) return <div class="batteries empty" />;

  const items: Item[] = [];
  if (settings.showPc && data.pc) {
    items.push({
      key: "pc",
      name: "Ce PC",
      percent: data.pc.percent,
      icon: ICONS.pc,
      charging: data.pc.charging || data.pc.plugged,
    });
  }
  for (const d of data.devices) {
    items.push({ key: `bt:${d.name}`, name: d.name, percent: d.percent, icon: ICONS[d.kind], charging: false });
  }

  if (items.length === 0) {
    return (
      <div class="batteries empty">
        <span class="icon big">{ICONS.headphones}</span>
        <span>Aucun appareil Bluetooth connecté</span>
      </div>
    );
  }

  return (
    <div class="batteries">
      <div class="gauges">
        {items.slice(0, 4).map((item) => (
          <Gauge key={item.key} item={item} showName={settings.showNames} />
        ))}
      </div>
      {data.devices.length === 0 && (
        <span class="hint">Connectez vos AirPods ou un casque : ils apparaîtront ici.</span>
      )}
    </div>
  );
}
