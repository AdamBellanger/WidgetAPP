import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "batteries",
  name: "Batteries",
  description: "Batterie du PC et des appareils Bluetooth connectés (AirPods, casque, souris…).",
  icon: "\uE83F",
  size: { min: { w: 160, h: 120 }, default: { w: 320, h: 160 }, max: { w: 640, h: 320 } },
  settings: {
    showPc: { kind: "toggle", label: "Afficher la batterie du PC", default: true },
    showNames: { kind: "toggle", label: "Afficher le nom des appareils", default: true },
  },
});
