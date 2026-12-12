import { describe, expect, it } from "vitest";
import { levelOf } from "./api";

describe("levelOf", () => {
  it("warns when low, never while charging", () => {
    expect(levelOf(80)).toBe("");
    expect(levelOf(20)).toBe("warn");
    expect(levelOf(10)).toBe("crit");
    expect(levelOf(5, true)).toBe("");
  });
});
