import { entry, type WidgetEntry } from "../core/widget";
import batteries from "./batteries/manifest";
import calendar from "./calendar/manifest";
import clock from "./clock/manifest";
import music from "./music/manifest";
import notes from "./notes/manifest";
import quickcalls from "./quickcalls/manifest";
import reminders from "./reminders/manifest";
import system from "./system/manifest";
import todo from "./todo/manifest";
import weather from "./weather/manifest";

/**
 * All available widgets. Adding a widget = creating `src/widgets/<id>/` with
 * manifest.ts, Widget.tsx and style.css, then adding one line here.
 */
export const widgets: WidgetEntry[] = [
  entry(clock, () => import("./clock/Widget")),
  entry(calendar, () => import("./calendar/Widget")),
  entry(weather, () => import("./weather/Widget")),
  entry(music, () => import("./music/Widget")),
  entry(reminders, () => import("./reminders/Widget")),
  entry(quickcalls, () => import("./quickcalls/Widget")),
  entry(notes, () => import("./notes/Widget")),
  entry(todo, () => import("./todo/Widget")),
  entry(batteries, () => import("./batteries/Widget")),
  entry(system, () => import("./system/Widget")),
];

export const widgetsByType = new Map(widgets.map((w) => [w.manifest.id, w]));
