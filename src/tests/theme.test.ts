import { describe, expect, it } from "vitest";
import { resolveTheme } from "../lib/utils/theme";

describe("resolveTheme", () => {
  it("folgt bei 'system' der OS-Einstellung", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("überschreibt die OS-Einstellung bei expliziter Wahl", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
});
