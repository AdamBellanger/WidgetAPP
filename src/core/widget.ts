import type { ComponentType } from "preact";
import type { Schema, SettingsOf } from "./schema";

export interface Size {
  w: number;
  h: number;
}

export interface WidgetManifest<S extends Schema = Schema> {
  /** Stable type id, also the folder name: `src/widgets/<id>/`. */
  id: string;
  name: string;
  description: string;
  /** Glyph from the Segoe Fluent Icons font (e.g. ""). */
  icon: string;
  size: { min: Size; default: Size; max: Size };
  settings: S;
}

export interface WidgetProps<S extends Schema = Schema> {
  instanceId: string;
  settings: SettingsOf<S>;
  /** False while hidden, suspended (game mode) or the document is not visible: pause timers. */
  active: boolean;
  editMode: boolean;
}

export interface WidgetModule<S extends Schema = Schema> {
  default: ComponentType<WidgetProps<S>>;
}

export interface WidgetEntry<S extends Schema = Schema> {
  manifest: WidgetManifest<S>;
  /** Lazy import so each window only loads the code and CSS of its own widget. */
  load: () => Promise<WidgetModule<S>>;
}

/** Identity helper that keeps the settings type inferred from the schema. */
export function defineWidget<const S extends Schema>(manifest: WidgetManifest<S>): WidgetManifest<S> {
  return manifest;
}

export function entry<S extends Schema>(
  manifest: WidgetManifest<S>,
  load: () => Promise<WidgetModule<S>>,
): WidgetEntry {
  return { manifest, load } as unknown as WidgetEntry;
}
