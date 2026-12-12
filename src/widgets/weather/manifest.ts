import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "weather",
  name: "Météo",
  description: "Conditions actuelles et prévisions (Open-Meteo, sans compte).",
  icon: "",
  size: { min: { w: 160, h: 160 }, default: { w: 320, h: 200 }, max: { w: 640, h: 560 } },
  settings: {
    here: { kind: "toggle", label: "Utiliser ma position (localisation Windows)", default: true },
    city: {
      kind: "text",
      label: "Ville (si la position est désactivée ou indisponible)",
      default: "Paris",
      placeholder: "Ex. : Lyon ou Paris, US",
      maxLength: 100,
    },
    unit: {
      kind: "select",
      label: "Unité",
      default: "celsius",
      options: [
        { value: "celsius", label: "Celsius (°C)" },
        { value: "fahrenheit", label: "Fahrenheit (°F)" },
      ],
    },
    sky: { kind: "toggle", label: "Fond selon le ciel", default: true },
  },
});
