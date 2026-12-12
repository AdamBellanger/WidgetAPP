import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "calendar",
  name: "Calendrier",
  description: "Le mois en cours, le jour courant et les numéros de semaine ISO.",
  icon: "",
  size: { min: { w: 200, h: 200 }, default: { w: 320, h: 300 }, max: { w: 640, h: 520 } },
  settings: {
    weekNumbers: { kind: "toggle", label: "Numéros de semaine (ISO)", default: true },
    highlightWeekend: { kind: "toggle", label: "Atténuer le week-end", default: true },
  },
});
