/** Mirrors of the Rust types exchanged over IPC (see src-tauri/src/config.rs, state.rs). */

export type ThemeMode = "system" | "dark" | "light";

export interface GlobalSettings {
  theme: ThemeMode;
  accent: string;
  autostart: boolean;
  gameMode: boolean;
  pinToDesktop: boolean;
  experimentalAcrylic: boolean;
  gridSize: number;
  onboarded: boolean;
}

export type SettingValue = string | number | boolean;

export interface Instance {
  id: string;
  type: string;
  monitor: string | null;
  x: number;
  y: number;
  w: number;
  h: number;
  scale: number;
  settings: Record<string, SettingValue>;
}

export interface Config {
  schemaVersion: number;
  global: GlobalSettings;
  instances: Instance[];
}

export interface Runtime {
  editMode: boolean;
  hidden: boolean;
  suspended: boolean;
}
