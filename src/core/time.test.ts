import { describe, expect, it } from "vitest";
import {
  formatBytes,
  formatDuration,
  fromLocalInput,
  isoWeek,
  monthGrid,
  msUntilMidnight,
  msUntilNext,
  msUntilNextLocalMinute,
  percent,
  sameDay,
  toLocalInput,
} from "./time";

describe("alignment", () => {
  it("aligns on period boundaries", () => {
    expect(msUntilNext(60_000 * 5 + 1_500, 60_000)).toBe(58_500);
    expect(msUntilNext(10_000, 1_000)).toBe(1_000);
    expect(msUntilNext(10_250, 1_000)).toBe(750);
  });
  it("computes the next local minute", () => {
    expect(msUntilNextLocalMinute(new Date(2025, 0, 1, 10, 0, 59, 500))).toBe(500);
    expect(msUntilNextLocalMinute(new Date(2025, 0, 1, 10, 0, 0, 0))).toBe(60_000);
  });
  it("computes the next midnight", () => {
    expect(msUntilMidnight(new Date(2025, 5, 1, 23, 59, 0))).toBe(60_000);
  });
});

describe("isoWeek", () => {
  it.each([
    [new Date(2021, 0, 3), 2020, 53],
    [new Date(2021, 0, 4), 2021, 1],
    [new Date(2024, 11, 30), 2025, 1],
    [new Date(2026, 11, 12), 2026, 50],
    [new Date(2027, 0, 1), 2026, 53],
  ])("%s", (d, year, week) => {
    expect(isoWeek(d)).toEqual({ year, week });
  });
});

describe("monthGrid", () => {
  it("starts on Monday and covers the whole month", () => {
    const grid = monthGrid(2026, 11); // December 2026 starts on a Tuesday
    expect(grid).toHaveLength(6);
    const [firstWeek = []] = grid;
    expect(firstWeek[0]?.date.getDay()).toBe(1);
    expect(firstWeek[0]?.inMonth).toBe(false);
    expect(firstWeek[1]?.date.getDate()).toBe(1);
    const inMonth = grid.flat().filter((d) => d.inMonth);
    expect(inMonth).toHaveLength(31);
  });
});

describe("formatting", () => {
  it("formats durations", () => {
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(187_900)).toBe("3:07");
    expect(formatDuration(3_723_000)).toBe("1:02:03");
    expect(formatDuration(-5)).toBe("0:00");
  });
  it("formats bytes in French", () => {
    expect(formatBytes(512)).toBe("512 o");
    expect(formatBytes(1536)).toBe("1,5 Ko");
    expect(formatBytes(512 * 1024 ** 3)).toBe("512 Go");
  });
  it("computes percentages", () => {
    expect(percent(1, 4)).toBe(25);
    expect(percent(5, 0)).toBe(0);
    expect(percent(9, 4)).toBe(100);
  });
  it("round-trips local datetime inputs", () => {
    const d = new Date(2026, 2, 29, 8, 5);
    expect(toLocalInput(d)).toBe("2026-03-29T08:05");
    expect(fromLocalInput("2026-03-29T08:05")?.getTime()).toBe(d.getTime());
    expect(fromLocalInput("2026-02-30T08:05")).toBeNull();
    expect(fromLocalInput("nope")).toBeNull();
  });
  it("compares days", () => {
    expect(sameDay(new Date(2026, 1, 1, 0, 0), new Date(2026, 1, 1, 23, 59))).toBe(true);
    expect(sameDay(new Date(2026, 1, 1), new Date(2026, 1, 2))).toBe(false);
  });
});
