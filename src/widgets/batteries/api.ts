import { invoke } from "@tauri-apps/api/core";

export type DeviceKind = "headphones" | "mouse" | "keyboard" | "phone" | "controller" | "other";

export interface DeviceBattery {
  name: string;
  percent: number;
  kind: DeviceKind;
}

export interface Batteries {
  pc: { percent: number; charging: boolean; plugged: boolean } | null;
  devices: DeviceBattery[];
}

/** Local read in Rust: PC power status and Bluetooth battery levels of connected devices. */
export const getBatteries = () => invoke<Batteries>("batteries_get");

export type Level = "" | "warn" | "crit";

/** Like iOS: orange at 20 % and below, red at 10 % and below, never while charging. */
export function levelOf(percent: number, charging = false): Level {
  if (charging) return "";
  return percent <= 10 ? "crit" : percent <= 20 ? "warn" : "";
}

export const ICONS: Record<DeviceKind | "pc", string> = {
  pc: "\uE7F8",
  headphones: "\uE7F6",
  mouse: "\uE962",
  keyboard: "\uE765",
  phone: "\uE8EA",
  controller: "\uE7FC",
  other: "\uE702",
};
