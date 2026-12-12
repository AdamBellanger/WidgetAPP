import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "system",
  name: "Système",
  description: "Processeur, mémoire, disque, réseau et batterie (si présente).",
  icon: "\uE9D9",
  size: { min: { w: 200, h: 140 }, default: { w: 320, h: 180 }, max: { w: 640, h: 400 } },
  settings: {
    interval: {
      kind: "select",
      label: "Rafraîchissement",
      default: "2000",
      options: [
        { value: "1000", label: "1 seconde" },
        { value: "2000", label: "2 secondes" },
        { value: "5000", label: "5 secondes" },
      ],
    },
    disk: {
      kind: "select",
      label: "Disque",
      default: "system",
      options: [
        { value: "system", label: "Disque système (C:)" },
        { value: "fullest", label: "Le plus rempli" },
      ],
    },
    network: { kind: "toggle", label: "Afficher le réseau", default: true },
  },
});
