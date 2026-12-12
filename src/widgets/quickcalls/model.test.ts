import { describe, expect, it } from "vitest";
import { hueOf, initials, isContactList } from "./model";

describe("quick calls model", () => {
  it("computes initials", () => {
    expect(initials("Adam Bellanger")).toBe("AB");
    expect(initials("  maman ")).toBe("M");
    expect(initials("Jean Pierre Martin")).toBe("JM");
    expect(initials("")).toBe("?");
  });
  it("hashes names to stable hues", () => {
    expect(hueOf("Maman")).toBe(hueOf("Maman"));
    expect(hueOf("Maman")).toBeGreaterThanOrEqual(0);
    expect(hueOf("Maman")).toBeLessThan(360);
  });
  it("validates stored contacts", () => {
    const ok = { id: "1", name: "A", target: "+33600000000", method: "tel", photo: null };
    expect(isContactList([ok])).toBe(true);
    expect(isContactList([{ ...ok, method: "skype" }])).toBe(false);
    expect(isContactList([{ ...ok, photo: "javascript:alert(1)" }])).toBe(false);
    expect(isContactList({})).toBe(false);
  });
});
