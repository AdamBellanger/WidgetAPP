import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "reminders",
  name: "Rappels",
  description: "Rappels ponctuels ou récurrents, avec notification Windows et report.",
  icon: "",
  size: { min: { w: 220, h: 180 }, default: { w: 300, h: 300 }, max: { w: 700, h: 900 } },
  settings: {
    showDone: { kind: "toggle", label: "Afficher les rappels passés", default: false },
  },
});
