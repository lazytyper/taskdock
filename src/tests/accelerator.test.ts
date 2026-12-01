import { describe, expect, it } from "vitest";
import {
  acceleratorFromEvent,
  canonicalAccelerator,
  formatAccelerator,
  matchesAccelerator,
  parseAccelerator,
} from "../lib/keyboard/accelerator";
import { SHORTCUT_ACTIONS } from "../lib/keyboard/actions";

function ev(init: Partial<KeyboardEventInit> & { key: string; code: string }) {
  return {
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...init,
  };
}

describe("parseAccelerator", () => {
  it("normalisiert Reihenfolge, Groß-/Kleinschreibung und Aliasse", () => {
    const acc = parseAccelerator("shift+control+k");
    expect(acc && canonicalAccelerator(acc)).toBe("Ctrl+Shift+K");
    expect(canonicalAccelerator(parseAccelerator("Win+Esc")!)).toBe("Super+Escape");
    expect(canonicalAccelerator(parseAccelerator("ctrl+alt+ArrowUp")!)).toBe("Ctrl+Alt+Up");
  });

  it("lehnt Unsinn ab", () => {
    expect(parseAccelerator("")).toBeNull();
    expect(parseAccelerator("Ctrl+")).toBeNull();
    expect(parseAccelerator("Ctrl")).toBeNull();
    expect(parseAccelerator("Ctrl+A+B")).toBeNull();
    expect(parseAccelerator("Ctrl+Bogus")).toBeNull();
  });

  it("akzeptiert alle Standardbelegungen", () => {
    for (const info of SHORTCUT_ACTIONS) {
      expect(parseAccelerator(info.defaultAccelerator), info.action).not.toBeNull();
    }
  });
});

describe("acceleratorFromEvent", () => {
  it("ignoriert reine Modifikatoren", () => {
    expect(acceleratorFromEvent(ev({ key: "Control", code: "ControlLeft", ctrlKey: true }))).toBeNull();
  });

  it("nimmt Buchstaben, Ziffern, Leertaste und F-Tasten auf", () => {
    expect(acceleratorFromEvent(ev({ key: "k", code: "KeyK", ctrlKey: true }))).toBe("Ctrl+K");
    expect(acceleratorFromEvent(ev({ key: "!", code: "Digit1", ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+1");
    expect(acceleratorFromEvent(ev({ key: " ", code: "Space", ctrlKey: true, altKey: true }))).toBe("Ctrl+Alt+Space");
    expect(acceleratorFromEvent(ev({ key: "F5", code: "F5" }))).toBe("F5");
    expect(acceleratorFromEvent(ev({ key: "ArrowLeft", code: "ArrowLeft", altKey: true }))).toBe("Alt+Left");
  });
});

describe("matchesAccelerator", () => {
  it("verlangt exakt die Modifikatoren", () => {
    const ctrlK = ev({ key: "k", code: "KeyK", ctrlKey: true });
    expect(matchesAccelerator(ctrlK, "Ctrl+K")).toBe(true);
    expect(matchesAccelerator({ ...ctrlK, shiftKey: true }, "Ctrl+K")).toBe(false);
    expect(matchesAccelerator({ ...ctrlK, altKey: true }, "Ctrl+K")).toBe(false);
    expect(matchesAccelerator(ev({ key: "k", code: "KeyK" }), "Ctrl+K")).toBe(false);
  });

  it("akzeptiert Cmd für Ctrl-Kürzel", () => {
    expect(matchesAccelerator(ev({ key: "n", code: "KeyN", metaKey: true }), "Ctrl+N")).toBe(true);
    expect(matchesAccelerator(ev({ key: "n", code: "KeyN", metaKey: true }), "Super+N")).toBe(true);
    expect(matchesAccelerator(ev({ key: "n", code: "KeyN", ctrlKey: true }), "Super+N")).toBe(false);
  });

  it("trifft Ziffern auch mit abweichendem key-Wert", () => {
    expect(matchesAccelerator(ev({ key: "1", code: "Digit1", ctrlKey: true }), "Ctrl+1")).toBe(true);
  });

  it("deaktivierte oder ungültige Kürzel treffen nie", () => {
    const e = ev({ key: "k", code: "KeyK", ctrlKey: true });
    expect(matchesAccelerator(e, null)).toBe(false);
    expect(matchesAccelerator(e, "kaputt+")).toBe(false);
  });
});

describe("formatAccelerator", () => {
  it("lokalisiert Strg/Esc", () => {
    expect(formatAccelerator("Ctrl+Alt+Space", "de")).toBe("Strg+Alt+Leertaste");
    expect(formatAccelerator("Ctrl+Alt+Space", "en")).toBe("Ctrl+Alt+Space");
    expect(formatAccelerator("Ctrl+Up", "de")).toBe("Strg+↑");
    expect(formatAccelerator(null, "de")).toBe("");
  });
});
