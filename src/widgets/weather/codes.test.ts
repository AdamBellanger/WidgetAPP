import { describe as suite, expect, it } from "vitest";
import { describe, errorMessage } from "./codes";

suite("weather codes", () => {
  it("maps known codes with day and night variants", () => {
    expect(describe(0, true)).toEqual({ label: "Ciel dégagé", emoji: "☀️", sky: "clear" });
    expect(describe(0, false).emoji).toBe("🌙");
    expect(describe(95).sky).toBe("storm");
    expect(describe(73).label).toBe("Neige");
  });
  it("falls back for unknown codes", () => {
    expect(describe(42).label).toBe("Conditions inconnues");
  });
  it("translates errors", () => {
    expect(errorMessage("not_found")).toMatch(/introuvable/);
    expect(errorMessage("offline")).toMatch(/hors ligne/);
    expect(errorMessage("location_denied")).toMatch(/Localisation désactivée/);
    expect(errorMessage("location_unavailable")).toMatch(/Position introuvable/);
    expect(errorMessage("weird")).toMatch(/indisponible/);
  });
});
