import { describe, expect, it } from "vitest";
import { defaultDue, nextFire, parseWallClock, toWallClock, whenLabel } from "./format";

const now = new Date(2026, 11, 12, 10, 0);

describe("reminder formatting", () => {
  it("labels relative days", () => {
    expect(whenLabel(new Date(2026, 11, 12, 14, 30), now)).toBe("Aujourd'hui 14:30");
    expect(whenLabel(new Date(2026, 11, 13, 8, 0), now)).toBe("Demain 08:00");
    expect(whenLabel(new Date(2026, 11, 11, 8, 0), now)).toBe("Hier 08:00");
    expect(whenLabel(new Date(2026, 11, 15, 8, 0), now)).toMatch(/^mar\. 15 déc\.? 08:00$/);
    expect(whenLabel(new Date(2027, 0, 20, 9, 0), now)).toMatch(/20 janv\.? 2027 09:00$/);
  });
  it("round-trips wall-clock strings", () => {
    const d = new Date(2026, 2, 29, 8, 0);
    expect(toWallClock(d)).toBe("2026-03-29T08:00:00");
    expect(parseWallClock("2026-03-29T08:00:00")?.getTime()).toBe(d.getTime());
  });
  it("uses the snooze time when present", () => {
    const r = {
      id: "1",
      title: "x",
      note: "",
      due: "2026-12-12T08:00:00",
      recurrence: "none" as const,
      snoozedUntil: "2026-12-12T08:05:00",
      done: false,
      lastFired: null,
    };
    expect(nextFire(r)?.getMinutes()).toBe(5);
    expect(nextFire({ ...r, snoozedUntil: null })?.getMinutes()).toBe(0);
  });
  it("proposes the next quarter hour, 30 min ahead", () => {
    expect(defaultDue(new Date(2026, 11, 12, 10, 7))).toEqual(new Date(2026, 11, 12, 10, 45));
    expect(defaultDue(new Date(2026, 11, 12, 23, 50))).toEqual(new Date(2026, 11, 13, 0, 30));
  });
});
