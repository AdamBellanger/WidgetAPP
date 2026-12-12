import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { core, store, subscribe } from "./api";
import { msUntilMidnight, msUntilNext, msUntilNextLocalMinute } from "./time";
import type { Config, Runtime } from "./types";

export function useConfig(): Config | null {
  const [config, setConfig] = useState<Config | null>(null);
  useEffect(() => {
    const off = subscribe("config://changed", setConfig);
    void core.getConfig().then(setConfig);
    return off;
  }, []);
  return config;
}

const DEFAULT_RUNTIME: Runtime = { editMode: false, hidden: false, suspended: false };

export function useRuntime(): Runtime {
  const [rt, setRt] = useState<Runtime>(DEFAULT_RUNTIME);
  useEffect(() => {
    const off = subscribe("runtime://changed", setRt);
    void core.getRuntime().then(setRt);
    return off;
  }, []);
  return rt;
}

export function useDocumentVisible(): boolean {
  const [visible, setVisible] = useState(document.visibilityState === "visible");
  useEffect(() => {
    const on = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return visible;
}

/** True when a widget should render live data and run timers. */
export function useActive(rt: Runtime): boolean {
  const visible = useDocumentVisible();
  return visible && !rt.hidden && !rt.suspended;
}

/**
 * Current time, refreshed on aligned boundaries (every second or every local minute) and only
 * while `active`: no timer at all runs for a hidden or suspended widget.
 */
export function useClock(period: "second" | "minute", active: boolean): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    if (!active) return;
    let timer = 0;
    const tick = () => {
      const d = new Date();
      setNow(d);
      const wait = period === "second" ? msUntilNext(d.getTime(), 1000) : msUntilNextLocalMinute(d);
      // +15 ms so we land just after the boundary, never just before it.
      timer = window.setTimeout(tick, wait + 15);
    };
    tick();
    return () => clearTimeout(timer);
  }, [period, active]);
  return now;
}

/** Today's date, refreshed once at local midnight (and when the widget becomes active again). */
export function useToday(active: boolean): Date {
  const [today, setToday] = useState(() => new Date());
  useEffect(() => {
    if (!active) return;
    let timer = 0;
    const tick = () => {
      const d = new Date();
      setToday(d);
      timer = window.setTimeout(tick, msUntilMidnight(d) + 500);
    };
    tick();
    return () => clearTimeout(timer);
  }, [active]);
  return today;
}

/**
 * Run `fn` now and then every `periodMs` while active (aligned to the period).
 * Changing `key` (e.g. a city setting) restarts the cycle immediately.
 */
export function usePolling(fn: () => void, periodMs: number, active: boolean, key = ""): void {
  const fnRef = useRef(fn);
  useLayoutEffect(() => {
    fnRef.current = fn;
  });
  useEffect(() => {
    if (!active) return;
    let timer = 0;
    const loop = () => {
      fnRef.current();
      timer = window.setTimeout(loop, msUntilNext(Date.now(), periodMs) + 15);
    };
    loop();
    return () => clearTimeout(timer);
  }, [periodMs, active, key]);
}

/**
 * State persisted in the Rust store under (scope, key), saved with a debounce and flushed when
 * the window is hidden or closed. `isValid` guards against corrupt or outdated data on disk.
 */
export function useStored<T>(scope: string, key: string, initial: T, isValid: (v: unknown) => v is T, delayMs = 500) {
  const [value, setValue] = useState<T>(initial);
  const [loaded, setLoaded] = useState(false);
  const pendingRef = useRef<{ timer: number; value: T } | null>(null);
  const validRef = useRef(isValid);

  useEffect(() => {
    let alive = true;
    void store.get(scope, key).then((v) => {
      if (!alive) return;
      if (validRef.current(v)) setValue(v);
      setLoaded(true);
    });
    return () => {
      alive = false;
    };
  }, [scope, key]);

  const flush = useCallback(() => {
    const p = pendingRef.current;
    if (!p) return;
    clearTimeout(p.timer);
    pendingRef.current = null;
    void store.set(scope, key, p.value);
  }, [scope, key]);

  useEffect(() => {
    const onHide = () => document.visibilityState === "hidden" && flush();
    document.addEventListener("visibilitychange", onHide);
    window.addEventListener("beforeunload", flush);
    return () => {
      document.removeEventListener("visibilitychange", onHide);
      window.removeEventListener("beforeunload", flush);
      flush();
    };
  }, [flush]);

  const update = useCallback(
    (next: T | ((prev: T) => T)) => {
      setValue((prev) => {
        const v = typeof next === "function" ? (next as (p: T) => T)(prev) : next;
        if (pendingRef.current) clearTimeout(pendingRef.current.timer);
        pendingRef.current = { value: v, timer: window.setTimeout(flush, delayMs) };
        return v;
      });
    },
    [flush, delayMs],
  );

  return [value, update, loaded] as const;
}
