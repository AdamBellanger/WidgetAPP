import { describe, expect, it } from "vitest";
import { appearanceSchema, defaultsOf, resolveSettings, type Schema } from "./schema";

const schema = {
  mode: {
    kind: "select",
    label: "Mode",
    default: "digital",
    options: [
      { value: "digital", label: "Numérique" },
      { value: "analog", label: "Analogique" },
    ],
  },
  seconds: { kind: "toggle", label: "Secondes", default: false },
  size: { kind: "number", label: "Taille", default: 10, min: 5, max: 20 },
  city: { kind: "text", label: "Ville", default: "Paris", maxLength: 5 },
  color: { kind: "color", label: "Couleur", default: "" },
} as const satisfies Schema;

describe("resolveSettings", () => {
  it("returns defaults for an empty object", () => {
    expect(defaultsOf(schema)).toEqual({ mode: "digital", seconds: false, size: 10, city: "Paris", color: "" });
  });
  it("keeps valid values and fixes invalid ones", () => {
    const s = resolveSettings(schema, {
      mode: "analog",
      seconds: "yes",
      size: 99,
      city: "Marseille",
      color: "red",
      extra: 1,
    });
    expect(s).toEqual({ mode: "analog", seconds: false, size: 20, city: "Marse", color: "" });
    expect("extra" in s).toBe(false);
  });
  it("rejects unknown select options and accepts hex colors", () => {
    const s = resolveSettings(schema, { mode: "binary", color: "#A1b2C3" });
    expect(s.mode).toBe("digital");
    expect(s.color).toBe("#A1b2C3");
  });
  it("provides appearance defaults", () => {
    expect(defaultsOf(appearanceSchema)).toEqual({ theme: "inherit", opacity: 100, accent: "", fontScale: 100 });
  });
});
