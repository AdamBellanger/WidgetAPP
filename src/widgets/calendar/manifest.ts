import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "calendar",
  name: "Calendrier",
  description: "Le mois en cours, les numéros de semaine ISO et vos événements iCloud.",
  icon: "",
  size: { min: { w: 200, h: 200 }, default: { w: 320, h: 300 }, max: { w: 640, h: 520 } },
  settings: {
    weekNumbers: { kind: "toggle", label: "Numéros de semaine (ISO)", default: true },
    highlightWeekend: { kind: "toggle", label: "Atténuer le week-end", default: true },
    showEvents: {
      kind: "toggle",
      label: "Événements iCloud (à connecter dans Réglages › Comptes)",
      default: true,
    },
  },
});
