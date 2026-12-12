import { defineWidget } from "../../core/widget";

const ZONES = [
  ["local", "Heure locale"],
  ["Europe/Paris", "Paris"],
  ["Europe/London", "Londres"],
  ["Europe/Berlin", "Berlin"],
  ["Europe/Madrid", "Madrid"],
  ["Europe/Lisbon", "Lisbonne"],
  ["Europe/Moscow", "Moscou"],
  ["Africa/Casablanca", "Casablanca"],
  ["Africa/Algiers", "Alger"],
  ["Africa/Dakar", "Dakar"],
  ["Africa/Abidjan", "Abidjan"],
  ["Africa/Johannesburg", "Johannesburg"],
  ["Asia/Dubai", "Dubaï"],
  ["Asia/Kolkata", "Bombay"],
  ["Asia/Bangkok", "Bangkok"],
  ["Asia/Singapore", "Singapour"],
  ["Asia/Shanghai", "Shanghai"],
  ["Asia/Tokyo", "Tokyo"],
  ["Asia/Seoul", "Séoul"],
  ["Australia/Sydney", "Sydney"],
  ["Pacific/Auckland", "Auckland"],
  ["Pacific/Noumea", "Nouméa"],
  ["Pacific/Tahiti", "Papeete"],
  ["America/Montreal", "Montréal"],
  ["America/New_York", "New York"],
  ["America/Chicago", "Chicago"],
  ["America/Denver", "Denver"],
  ["America/Los_Angeles", "Los Angeles"],
  ["America/Mexico_City", "Mexico"],
  ["America/Sao_Paulo", "São Paulo"],
  ["America/Martinique", "Martinique"],
  ["Indian/Reunion", "La Réunion"],
  ["UTC", "UTC"],
] as const;

export default defineWidget({
  id: "clock",
  name: "Horloge",
  description: "Analogique ou numérique, avec le fuseau horaire de votre choix.",
  icon: "",
  size: { min: { w: 140, h: 140 }, default: { w: 200, h: 200 }, max: { w: 480, h: 480 } },
  settings: {
    mode: {
      kind: "select",
      label: "Style",
      default: "analog",
      options: [
        { value: "analog", label: "Analogique" },
        { value: "digital", label: "Numérique" },
      ],
    },
    timeZone: {
      kind: "select",
      label: "Fuseau horaire",
      default: "local",
      options: ZONES.map(([value, label]) => ({ value, label })),
    },
    seconds: { kind: "toggle", label: "Afficher les secondes", default: true },
    hour12: { kind: "toggle", label: "Format 12 h", default: false },
    showDate: { kind: "toggle", label: "Afficher la date", default: true },
  },
});

export function zoneLabel(zone: string): string {
  return ZONES.find(([z]) => z === zone)?.[1] ?? zone;
}
