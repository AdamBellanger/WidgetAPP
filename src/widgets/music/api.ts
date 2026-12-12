import { invoke } from "@tauri-apps/api/core";

export interface MediaState {
  available: boolean;
  source: string;
  title: string;
  artist: string;
  album: string;
  artwork: string | null;
  playing: boolean;
  canPlayPause: boolean;
  canNext: boolean;
  canPrevious: boolean;
  positionMs: number;
  durationMs: number;
  updatedAtMs: number;
}

/** An Apple Music album played earlier, offered again when nothing plays. */
export interface RecentItem {
  album: string;
  artist: string;
  artwork: string | null;
  url: string | null;
  pageTitle: string | null;
  playedAtMs: number;
}

declare module "../../core/api" {
  interface AppEvents {
    "media://changed": MediaState;
    "media://recent": RecentItem[];
  }
}

export const getMedia = () => invoke<MediaState>("media_get");
export const mediaControl = (action: "toggle" | "next" | "previous") => invoke<boolean>("media_control", { action });
export const getRecent = () => invoke<RecentItem[]>("media_recent");
/** Starts Apple Music if needed, opens the album and presses Play (takes a few seconds). */
export const playRecent = (index: number, minimize: boolean) => invoke<null>("media_play_recent", { index, minimize });
export const openAppleMusic = () => invoke<null>("media_open_app");

/** Text of a rejected command, whatever shape it took. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Erreur inconnue";
}

/** Current position, extrapolated from the last timeline update while playing. */
export function currentPosition(s: MediaState, nowMs: number): number {
  const elapsed = s.playing ? Math.max(0, nowMs - s.updatedAtMs) : 0;
  const pos = s.positionMs + elapsed;
  return s.durationMs > 0 ? Math.min(pos, s.durationMs) : pos;
}

const SOURCES: [RegExp, string][] = [
  [/spotify/i, "Spotify"],
  [/applemusic/i, "Apple Music"],
  [/deezer/i, "Deezer"],
  [/tidal/i, "Tidal"],
  [/zunemusic|mediaplayer/i, "Lecteur multimédia"],
  [/vlc/i, "VLC"],
  [/msedge/i, "Microsoft Edge"],
  [/chrome/i, "Google Chrome"],
  [/firefox/i, "Firefox"],
  [/brave/i, "Brave"],
  [/opera/i, "Opera"],
  [/foobar/i, "foobar2000"],
  [/musicbee/i, "MusicBee"],
];

/** Friendly player name from an AppUserModelId ("Spotify.exe", "AppleInc.AppleMusicWin_…!App"). */
export function sourceName(aumid: string): string {
  for (const [re, name] of SOURCES) if (re.test(aumid)) return name;
  const base = aumid.split("!")[0]?.split("\\").pop() ?? aumid;
  return base.replace(/\.exe$/i, "").replace(/_[a-z0-9]{13}$/i, "");
}
