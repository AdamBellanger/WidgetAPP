import type { Appearance } from "./schema";
import type { GlobalSettings } from "./types";

export type ResolvedTheme = "dark" | "light";

export function systemTheme(): ResolvedTheme {
  return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

export function resolveTheme(global: GlobalSettings, appearance?: Appearance): ResolvedTheme {
  const local = appearance?.theme;
  if (local === "dark" || local === "light") return local;
  return global.theme === "system" ? systemTheme() : global.theme;
}

export function hexToRgb(hex: string): [number, number, number] | null {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m?.[1]) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Black or white, whichever reads better on the given color (WCAG relative luminance). */
export function readableOn(hex: string): "#000" | "#fff" {
  const rgb = hexToRgb(hex);
  if (!rgb) return "#fff";
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  const lum = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
  return lum > 0.4 ? "#000" : "#fff";
}

/** Apply theme tokens to the document root. */
export function applyTheme(global: GlobalSettings, appearance?: Appearance): void {
  const root = document.documentElement;
  const accent = appearance?.accent || global.accent;
  const rgb = hexToRgb(accent) ?? [10, 132, 255];
  root.dataset.theme = resolveTheme(global, appearance);
  root.style.setProperty("--accent", accent);
  root.style.setProperty("--accent-rgb", rgb.join(", "));
  root.style.setProperty("--on-accent", readableOn(accent));
  root.style.setProperty("--surface-opacity", String((appearance?.opacity ?? 100) / 100));
  root.style.setProperty("--font-scale", String((appearance?.fontScale ?? 100) / 100));
}
