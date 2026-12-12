import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "todo",
  name: "To-do",
  description: "Une liste de tâches simple : ajouter, cocher, supprimer.",
  icon: "",
  size: { min: { w: 200, h: 160 }, default: { w: 280, h: 300 }, max: { w: 700, h: 900 } },
  settings: {
    title: { kind: "text", label: "Titre", default: "À faire", maxLength: 40 },
    hideDone: { kind: "toggle", label: "Masquer les tâches terminées", default: false },
  },
});
