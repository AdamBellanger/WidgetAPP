import { describe, expect, it } from "vitest";
import { hexToRgb, readableOn } from "./theme";

describe("theme helpers", () => {
  it("parses hex colors", () => {
    expect(hexToRgb("#0a84ff")).toEqual([10, 132, 255]);
    expect(hexToRgb("#FFF")).toBeNull();
    expect(hexToRgb("blue")).toBeNull();
  });
  it("picks a readable text color", () => {
    expect(readableOn("#ffd60a")).toBe("#000");
    expect(readableOn("#0a84ff")).toBe("#fff");
    expect(readableOn("#1c1c1e")).toBe("#fff");
  });
});
