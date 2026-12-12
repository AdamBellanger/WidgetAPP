import { describe, expect, it } from "vitest";
import { currentPosition, errorText, sourceName, type MediaState } from "./api";

const base: MediaState = {
  available: true,
  source: "Spotify.exe",
  title: "t",
  artist: "a",
  album: "",
  artwork: null,
  playing: true,
  canPlayPause: true,
  canNext: true,
  canPrevious: true,
  positionMs: 30_000,
  durationMs: 200_000,
  updatedAtMs: 1_000_000,
};

describe("music helpers", () => {
  it("extrapolates the position while playing, clamped to the duration", () => {
    expect(currentPosition(base, 1_005_000)).toBe(35_000);
    expect(currentPosition({ ...base, playing: false }, 1_005_000)).toBe(30_000);
    expect(currentPosition(base, 9_000_000)).toBe(200_000);
    expect(currentPosition(base, 900_000)).toBe(30_000);
  });
  it("names players", () => {
    expect(sourceName("Spotify.exe")).toBe("Spotify");
    expect(sourceName("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App")).toBe("Apple Music");
    expect(sourceName("MSEdge")).toBe("Microsoft Edge");
    expect(sourceName("SomeVendor.CoolPlayer_abcdefghijklm!App")).toBe("SomeVendor.CoolPlayer");
    expect(sourceName("C:\\Apps\\tunes.exe")).toBe("tunes");
  });
});

describe("errorText", () => {
  it("reads command errors of any shape", () => {
    expect(errorText("Album introuvable")).toBe("Album introuvable");
    expect(errorText(new Error("boom"))).toBe("boom");
    expect(errorText(42)).toBe("Erreur inconnue");
  });
});
