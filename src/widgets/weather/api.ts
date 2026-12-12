import { invoke } from "@tauri-apps/api/core";

export interface Place {
  name: string;
  country: string | null;
  countryCode: string | null;
  admin1: string | null;
}

export interface Report {
  place: Place;
  unit: "celsius" | "fahrenheit";
  current: { temperature: number; apparent: number; humidity: number; wind: number; code: number; isDay: boolean };
  hourly: { time: string; temperature: number; code: number }[];
  daily: { date: string; code: number; max: number; min: number; precipitation: number | null }[];
}

export interface WeatherResponse {
  report: Report;
  fetchedAt: number;
  stale: boolean;
}

/** Rust fetches and caches (15 min); the webview never touches the network. */
export const getWeather = (city: string, unit: string) => invoke<WeatherResponse>("weather_get", { city, unit });
