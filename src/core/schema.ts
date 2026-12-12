import type { SettingValue } from "./types";

/** Declarative, typed settings schema rendered by the manager's generic form. */
export interface SelectField {
  kind: "select";
  label: string;
  default: string;
  options: readonly { value: string; label: string }[];
}
export interface TextField {
  kind: "text";
  label: string;
  default: string;
  placeholder?: string;
  maxLength?: number;
}
export interface ToggleField {
  kind: "toggle";
  label: string;
  default: boolean;
}
export interface NumberField {
  kind: "number";
  label: string;
  default: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
}
export interface ColorField {
  kind: "color";
  label: string;
  /** Empty string means "inherit the global accent". */
  default: string;
}

export type Field = SelectField | TextField | ToggleField | NumberField | ColorField;
export type Schema = Record<string, Field>;

type ValueOf<F extends Field> = F extends ToggleField ? boolean : F extends NumberField ? number : string;

/** The settings object type inferred from a schema. */
export type SettingsOf<S extends Schema> = { -readonly [K in keyof S]: ValueOf<S[K]> };

/** Appearance settings shared by every widget. */
export const appearanceSchema = {
  theme: {
    kind: "select",
    label: "Thème",
    default: "inherit",
    options: [
      { value: "inherit", label: "Global" },
      { value: "dark", label: "Verre sombre" },
      { value: "light", label: "Verre clair" },
    ],
  },
  opacity: { kind: "number", label: "Opacité", default: 100, min: 30, max: 100, step: 5, unit: "%" },
  accent: { kind: "color", label: "Couleur d'accent", default: "" },
  fontScale: { kind: "number", label: "Taille du texte", default: 100, min: 80, max: 140, step: 5, unit: "%" },
} as const satisfies Schema;

export type Appearance = SettingsOf<typeof appearanceSchema>;

function coerce(field: Field, raw: SettingValue | undefined): SettingValue {
  switch (field.kind) {
    case "toggle":
      return typeof raw === "boolean" ? raw : field.default;
    case "number": {
      const n = typeof raw === "number" ? raw : Number.NaN;
      return Number.isFinite(n) ? Math.min(field.max, Math.max(field.min, n)) : field.default;
    }
    case "select":
      return typeof raw === "string" && field.options.some((o) => o.value === raw) ? raw : field.default;
    case "color":
      return typeof raw === "string" && (raw === "" || /^#[0-9a-f]{6}$/i.test(raw)) ? raw : field.default;
    case "text": {
      if (typeof raw !== "string") return field.default;
      return field.maxLength ? raw.slice(0, field.maxLength) : raw;
    }
  }
}

/** Merge stored values with schema defaults, dropping invalid values. */
export function resolveSettings<S extends Schema>(schema: S, stored: Record<string, SettingValue>): SettingsOf<S> {
  const out: Record<string, SettingValue> = {};
  for (const [key, field] of Object.entries(schema)) out[key] = coerce(field, stored[key]);
  return out as SettingsOf<S>;
}

export function defaultsOf<S extends Schema>(schema: S): SettingsOf<S> {
  return resolveSettings(schema, {});
}
