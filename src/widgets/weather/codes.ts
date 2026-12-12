/** WMO weather interpretation codes used by Open-Meteo. */
export type Sky = "clear" | "cloudy" | "overcast" | "fog" | "rain" | "snow" | "storm";

interface CodeInfo {
  label: string;
  day: string;
  night: string;
  sky: Sky;
}

const TABLE: Record<number, CodeInfo> = {
  0: { label: "Ciel dégagé", day: "☀️", night: "🌙", sky: "clear" },
  1: { label: "Plutôt dégagé", day: "🌤️", night: "🌙", sky: "clear" },
  2: { label: "Partiellement nuageux", day: "⛅", night: "☁️", sky: "cloudy" },
  3: { label: "Couvert", day: "☁️", night: "☁️", sky: "overcast" },
  45: { label: "Brouillard", day: "🌫️", night: "🌫️", sky: "fog" },
  48: { label: "Brouillard givrant", day: "🌫️", night: "🌫️", sky: "fog" },
  51: { label: "Bruine légère", day: "🌦️", night: "🌧️", sky: "rain" },
  53: { label: "Bruine", day: "🌦️", night: "🌧️", sky: "rain" },
  55: { label: "Bruine dense", day: "🌧️", night: "🌧️", sky: "rain" },
  56: { label: "Bruine verglaçante", day: "🌧️", night: "🌧️", sky: "rain" },
  57: { label: "Bruine verglaçante", day: "🌧️", night: "🌧️", sky: "rain" },
  61: { label: "Pluie faible", day: "🌦️", night: "🌧️", sky: "rain" },
  63: { label: "Pluie", day: "🌧️", night: "🌧️", sky: "rain" },
  65: { label: "Forte pluie", day: "🌧️", night: "🌧️", sky: "rain" },
  66: { label: "Pluie verglaçante", day: "🌧️", night: "🌧️", sky: "rain" },
  67: { label: "Pluie verglaçante", day: "🌧️", night: "🌧️", sky: "rain" },
  71: { label: "Neige faible", day: "🌨️", night: "🌨️", sky: "snow" },
  73: { label: "Neige", day: "🌨️", night: "🌨️", sky: "snow" },
  75: { label: "Forte neige", day: "❄️", night: "❄️", sky: "snow" },
  77: { label: "Grains de neige", day: "🌨️", night: "🌨️", sky: "snow" },
  80: { label: "Averses", day: "🌦️", night: "🌧️", sky: "rain" },
  81: { label: "Averses", day: "🌦️", night: "🌧️", sky: "rain" },
  82: { label: "Fortes averses", day: "🌧️", night: "🌧️", sky: "rain" },
  85: { label: "Averses de neige", day: "🌨️", night: "🌨️", sky: "snow" },
  86: { label: "Averses de neige", day: "🌨️", night: "🌨️", sky: "snow" },
  95: { label: "Orage", day: "⛈️", night: "⛈️", sky: "storm" },
  96: { label: "Orage et grêle", day: "⛈️", night: "⛈️", sky: "storm" },
  99: { label: "Orage et grêle", day: "⛈️", night: "⛈️", sky: "storm" },
};

const UNKNOWN: CodeInfo = { label: "Conditions inconnues", day: "🌡️", night: "🌡️", sky: "cloudy" };

export function describe(code: number, isDay = true): { label: string; emoji: string; sky: Sky } {
  const info = TABLE[code] ?? UNKNOWN;
  return { label: info.label, emoji: isDay ? info.day : info.night, sky: info.sky };
}

/** User-facing message for an error code returned by Rust. */
export function errorMessage(code: string): string {
  switch (code) {
    case "not_found":
      return "Ville introuvable. Vérifiez son nom dans les réglages.";
    case "offline":
      return "Météo indisponible hors ligne.";
    case "location_denied":
      return "Localisation désactivée dans Windows. Activez-la ou indiquez une ville dans les réglages.";
    case "location_unavailable":
      return "Position introuvable. Indiquez une ville dans les réglages.";
    default:
      return "Météo momentanément indisponible.";
  }
}
