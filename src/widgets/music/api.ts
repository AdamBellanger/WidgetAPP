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

declare module "../../core/api" {
  interface AppEvents {
    "media://changed": MediaState;
  }
}

export const getMedia = () => invoke<MediaState>("media_get");
export const mediaControl = (action: "toggle" | "next" | "previous") => invoke<boolean>("media_control", { action });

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
