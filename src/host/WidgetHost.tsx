import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useMemo, useState } from "preact/hooks";
import { useActive, useConfig, useRuntime } from "../core/hooks";
import { appearanceSchema, resolveSettings } from "../core/schema";
import { applyTheme } from "../core/theme";
import type { WidgetModule } from "../core/widget";
import { widgetsByType } from "../widgets/registry";
import { EditOverlay } from "./EditOverlay";
import { ErrorBoundary } from "./ErrorBoundary";
import "../styles/widget.css";

/** Renders one widget instance in its own transparent window. Knows nothing about widget types. */
export function WidgetHost({ instanceId }: { instanceId: string }) {
  const config = useConfig();
  const rt = useRuntime();
  const active = useActive(rt);
  const inst = config?.instances.find((i) => i.id === instanceId);
  const entry = inst ? widgetsByType.get(inst.type) : undefined;
  const [mod, setMod] = useState<WidgetModule | null>(null);
  const [systemThemeTick, setSystemThemeTick] = useState(0);

  useEffect(() => {
    if (!entry) return;
    let alive = true;
    void entry.load().then((m) => alive && setMod(m));
    return () => {
      alive = false;
    };
  }, [entry]);

  const stored = inst?.settings;
  const appearance = useMemo(() => resolveSettings(appearanceSchema, stored ?? {}), [stored]);
  const settings = useMemo(
    () => (entry ? resolveSettings(entry.manifest.settings, stored ?? {}) : null),
    [entry, stored],
  );

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const on = () => setSystemThemeTick((t) => t + 1);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);

  useEffect(() => {
    if (!config) return;
    applyTheme(config.global, appearance);
    document.documentElement.dataset.acrylic = String(config.global.experimentalAcrylic);
  }, [config, appearance, systemThemeTick]);

  useEffect(() => {
    if (!entry) return;
    const { min, max } = entry.manifest.size;
    const win = getCurrentWindow();
    void win.setMinSize(new LogicalSize(min.w, min.h));
    void win.setMaxSize(new LogicalSize(max.w, max.h));
  }, [entry]);

  if (!config) return null;
  if (!inst) return null;
  if (!entry) {
    return (
      <div class="surface">
        <div class="widget-error">Type de widget inconnu : {inst.type}</div>
        {rt.editMode && <EditOverlay instanceId={instanceId} name={inst.type} />}
      </div>
    );
  }

  const Widget = mod?.default;
  return (
    <div class="surface" data-widget={entry.manifest.id}>
      <div class="content">
        {Widget && settings && (
          <ErrorBoundary>
            <Widget instanceId={instanceId} settings={settings} active={active} editMode={rt.editMode} />
          </ErrorBoundary>
        )}
      </div>
      {rt.editMode && <EditOverlay instanceId={instanceId} name={entry.manifest.name} />}
    </div>
  );
}
