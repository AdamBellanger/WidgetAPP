import { entry, type WidgetEntry } from "../core/widget";
import clock from "./clock/manifest";

/**
 * All available widgets. Adding a widget = creating `src/widgets/<id>/` with
 * manifest.ts, Widget.tsx and style.css, then adding one line here.
 */
export const widgets: WidgetEntry[] = [entry(clock, () => import("./clock/Widget"))];

export const widgetsByType = new Map(widgets.map((w) => [w.manifest.id, w]));
