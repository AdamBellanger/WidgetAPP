import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Config, GlobalSettings, Instance, Runtime, SettingValue } from "./types";

/**
 * Typed wrappers around the Rust commands of the core. The frontend never talks to the
 * network: everything goes through these commands (see the CSP in tauri.conf.json).
 */
export const core = {
  getConfig: () => invoke<Config>("get_config"),
  getRuntime: () => invoke<Runtime>("get_runtime"),
  setEditMode: (enabled: boolean) => invoke<null>("set_edit_mode", { enabled }),
  setHidden: (hidden: boolean) => invoke<null>("set_hidden", { hidden }),
  addInstance: (kind: string, w: number, h: number, settings?: Record<string, SettingValue>) =>
    invoke<Instance>("add_instance", { kind, w, h, settings }),
  duplicateInstance: (id: string) => invoke<Instance>("duplicate_instance", { id }),
  removeInstance: (id: string) => invoke<null>("remove_instance", { id }),
  updateInstanceSettings: (id: string, settings: Record<string, SettingValue>) =>
    invoke<null>("update_instance_settings", { id, settings }),
  updateGlobal: (global: GlobalSettings) => invoke<null>("update_global", { global }),
  openManager: (tab?: string, focus?: string) => invoke<null>("open_manager", { tab, focus }),
  quit: () => invoke<null>("quit_app"),
};

/** Per-instance JSON storage (notes, to-dos…), persisted by Rust in %APPDATA%. */
export const store = {
  /** Raw stored JSON (unknown: it comes from disk and must be validated by the caller). */
  get: (scope: string, key: string) => invoke<unknown>("store_get", { scope, key }),
  set: (scope: string, key: string, value: unknown) => invoke<null>("store_set", { scope, key, value }),
};

/**
 * Events emitted by Rust, with their payload types. Widgets that rely on their own Rust
 * events extend this interface through declaration merging (`declare module`), so the core
 * stays free of widget-specific code.
 */
export interface AppEvents {
  "config://changed": Config;
  "runtime://changed": Runtime;
  "manager://navigate": { tab: string | null; focus: string | null };
}

/** Subscribe to a Rust event; returns a synchronous unsubscribe function. */
export function subscribe<E extends keyof AppEvents>(event: E, cb: (payload: AppEvents[E]) => void): () => void {
  let disposed = false;
  let unlisten: (() => void) | undefined;
  void listen<AppEvents[E]>(event, (e) => {
    cb(e.payload);
  }).then((u) => {
    if (disposed) u();
    else unlisten = u;
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
}
