import { describe, expect, it } from "vitest";
import { onDay, upcoming, type CalEvent } from "./api";

const ev = (over: Partial<CalEvent>): CalEvent => ({
  uid: "u",
  title: "T",
  location: null,
  allDay: false,
  start: "2026-12-15T09:00:00Z",
  end: "2026-12-15T10:00:00Z",
  calendar: "Domicile",
  color: null,
  ...over,
});

describe("calendar events", () => {
  it("places all-day events on their local days, end exclusive", () => {
    const e = ev({ allDay: true, start: "2026-12-24", end: "2026-12-26" });
    expect(onDay(e, new Date(2026, 11, 23))).toBe(false);
    expect(onDay(e, new Date(2026, 11, 24))).toBe(true);
    expect(onDay(e, new Date(2026, 11, 25, 23))).toBe(true);
    expect(onDay(e, new Date(2026, 11, 26))).toBe(false);
  });

  it("lists upcoming and ongoing events in order", () => {
    const now = new Date("2026-12-15T09:30:00Z");
    const list = upcoming(
      [
        ev({ uid: "later", start: "2026-12-20T09:00:00Z", end: "2026-12-20T10:00:00Z" }),
        ev({ uid: "past", start: "2026-12-14T09:00:00Z", end: "2026-12-14T10:00:00Z" }),
        ev({ uid: "now" }),
      ],
      now,
      5,
    );
    expect(list.map((e) => e.uid)).toEqual(["now", "later"]);
  });
});
