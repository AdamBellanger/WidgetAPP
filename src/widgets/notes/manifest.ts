import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "notes",
  name: "Notes rapides",
  description: "Un bloc-notes toujours sous la main, enregistré automatiquement.",
  icon: "",
  size: { min: { w: 180, h: 140 }, default: { w: 280, h: 260 }, max: { w: 800, h: 900 } },
  settings: {
    title: { kind: "text", label: "Titre", default: "Notes", maxLength: 40 },
    font: {
      kind: "select",
      label: "Police",
      default: "sans",
      options: [
        { value: "sans", label: "Segoe UI" },
        { value: "mono", label: "Cascadia Mono" },
        { value: "hand", label: "Ink Free" },
      ],
    },
    paper: { kind: "toggle", label: "Teinte papier (jaune)", default: true },
  },
});
