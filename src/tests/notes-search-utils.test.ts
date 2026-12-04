import { describe, expect, it } from "vitest";
import { handleGlobalShortcut } from "../lib/keyboard/shortcuts";
import { captureStore } from "../lib/stores/capture.svelte";
import { focus } from "../lib/stores/focus.svelte";
import { matchesQuickFilter, notesUi } from "../lib/stores/notes.svelte";
import { searchUi } from "../lib/stores/search.svelte";
import { captureTypeForView, shell } from "../lib/stores/shell.svelte";
import { markedParts, rangeFor } from "../lib/utils/search-range";
import { normalizeTag } from "../lib/utils/tags";

describe("rangeFor", () => {
  const now = new Date(2026, 11, 1, 15, 30);

  it("liefert für 'any' keine Grenzen", () => {
    expect(rangeFor("any", now)).toEqual({ date_from: null, date_to: null });
  });

  it("deckt heute als halboffenes Intervall in lokaler Zeit ab", () => {
    const r = rangeFor("today", now);
    expect(new Date(r.date_from!).getTime()).toBe(new Date(2026, 11, 1).getTime());
    expect(new Date(r.date_to!).getTime()).toBe(new Date(2026, 11, 2).getTime());
  });

  it("schließt bei 'letzte 7 Tage' heute ein", () => {
    const r = rangeFor("7d", now);
    expect(new Date(r.date_from!).getTime()).toBe(new Date(2026, 10, 25).getTime());
    expect(new Date(r.date_to!).getTime()).toBe(new Date(2026, 11, 2).getTime());
  });

  it("behandelt benutzerdefinierte Tage inklusiv und toleriert leere Felder", () => {
    const r = rangeFor("custom", now, "2026-01-10", "2026-01-12");
    expect(new Date(r.date_from!).getTime()).toBe(new Date(2026, 0, 10).getTime());
    expect(new Date(r.date_to!).getTime()).toBe(new Date(2026, 0, 13).getTime());
    expect(rangeFor("custom", now, "", "kaputt")).toEqual({ date_from: null, date_to: null });
  });

  it("erzeugt UTC-Zeitstempel im Backend-Format", () => {
    expect(rangeFor("30d", now).date_from).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3})?Z$/);
  });
});

describe("markedParts", () => {
  it("zerlegt FTS-Marker in Treffer und Text", () => {
    expect(markedParts("Das \u0002Projekt\u0003 und \u0002Plan\u0003.")).toEqual([
      { text: "Das ", hit: false },
      { text: "Projekt", hit: true },
      { text: " und ", hit: false },
      { text: "Plan", hit: true },
      { text: ".", hit: false },
    ]);
  });

  it("verkraftet Text ohne Marker und offene Marker", () => {
    expect(markedParts("schlicht")).toEqual([{ text: "schlicht", hit: false }]);
    expect(markedParts("a\u0002b")).toEqual([
      { text: "a", hit: false },
      { text: "b", hit: true },
    ]);
    expect(markedParts("")).toEqual([]);
  });

  it("gibt HTML unverändert als Text zurück (Rendering escaped)", () => {
    expect(markedParts("<b>\u0002x\u0003</b>")).toEqual([
      { text: "<b>", hit: false },
      { text: "x", hit: true },
      { text: "</b>", hit: false },
    ]);
  });
});

describe("normalizeTag", () => {
  it("entfernt # und ersetzt Leerzeichen", () => {
    expect(normalizeTag("  #Mein Projekt ")).toBe("Mein-Projekt");
    expect(normalizeTag("##büro_2026")).toBe("büro_2026");
  });

  it("lehnt leere und ungültige Eingaben ab", () => {
    expect(normalizeTag("#")).toBeNull();
    expect(normalizeTag("a/b")).toBeNull();
    expect(normalizeTag("x".repeat(61))).toBeNull();
  });
});

describe("matchesQuickFilter", () => {
  const note = { title: "Überlegungen zum Umzug", preview: "Kisten packen", tag_names: ["privat"] };

  it("findet alle Begriffe unabhängig von Groß-/Kleinschreibung und Umlauten", () => {
    expect(matchesQuickFilter(note, "uberlegungen KISTEN")).toBe(true);
    expect(matchesQuickFilter(note, "privat umzug")).toBe(true);
    expect(matchesQuickFilter(note, "")).toBe(true);
  });

  it("verlangt jeden Begriff", () => {
    expect(matchesQuickFilter(note, "umzug arbeit")).toBe(false);
  });
});

describe("Stores", () => {
  it("leitet den Notizfilter aus dem Listenmodus ab", () => {
    notesUi.mode = "favorites";
    expect(notesUi.filter).toMatchObject({ archived: false, favorites_only: true });
    notesUi.mode = "archive";
    expect(notesUi.filter).toMatchObject({ archived: true, favorites_only: false });
    notesUi.mode = "active";
  });

  it("baut den Suchfilter und setzt ihn zurück", () => {
    searchUi.toggleType("note");
    searchUi.toggleType("task");
    searchUi.toggleType("task");
    searchUi.sort = "date";
    searchUi.includeArchived = false;
    expect(searchUi.filter(new Date())).toMatchObject({
      item_types: ["note"],
      sort: "date",
      include_archived: false,
      date_from: null,
    });
    searchUi.reset();
    expect(searchUi.filter(new Date())).toMatchObject({ item_types: null, sort: "relevance", include_archived: true });
  });

  it("springt per focus.open in die Zielansicht und übergibt das Ziel einmalig", () => {
    focus.open({ type: "note", id: "n1", archived: true });
    expect(shell.view).toBe("notes");
    expect(focus.take("task")).toBeNull();
    expect(focus.take("note")).toEqual({ type: "note", id: "n1", archived: true });
    expect(focus.take("note")).toBeNull();
  });

  it("öffnet Aufgaben mit Filter-Vorbelegung einmalig", () => {
    shell.openTasks("done");
    expect(shell.view).toBe("tasks");
    expect(shell.takeTasksFilter()).toBe("done");
    expect(shell.takeTasksFilter()).toBeNull();
  });

  it("ordnet Nav-Bereichen den passenden Capture-Typ zu", () => {
    expect(captureTypeForView("tasks")).toBe("task");
    expect(captureTypeForView("events")).toBe("event");
    expect(captureTypeForView("calendar")).toBe("event");
    expect(captureTypeForView("notes")).toBe("note");
    expect(captureTypeForView("links")).toBe("link");
    expect(captureTypeForView("today")).toBeNull();
    expect(captureTypeForView("search")).toBeNull();
  });

  it("setzt den Capture-Typ-Tab beim Navigieren auf passende Bereiche", () => {
    captureStore.setTypeOverride(null);
    shell.navigate("today");
    expect(captureStore.typeOverride).toBeNull();

    shell.navigate("tasks");
    expect(captureStore.typeOverride).toBe("task");
    shell.navigate("events");
    expect(captureStore.typeOverride).toBe("event");
    shell.navigate("notes");
    expect(captureStore.typeOverride).toBe("note");
    shell.navigate("links");
    expect(captureStore.typeOverride).toBe("link");

    // Bereiche ohne Typ-Pendant lassen die bisherige Wahl stehen.
    shell.navigate("search");
    expect(captureStore.typeOverride).toBe("link");
  });
});

describe("handleGlobalShortcut", () => {
  const key = (k: string, mods: Partial<KeyboardEventInit> = {}) =>
    ({ key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods }) as KeyboardEvent;

  it("Strg+4 öffnet die Notizen, Strg+F die Suche", () => {
    shell.navigate("today");
    expect(handleGlobalShortcut(key("4", { ctrlKey: true }))).toBe(true);
    expect(shell.view).toBe("notes");
    const before = focus.searchFocusRequest;
    expect(handleGlobalShortcut(key("f", { ctrlKey: true }))).toBe(true);
    expect(shell.view).toBe("search");
    expect(focus.searchFocusRequest).toBe(before + 1);
  });

  it("ignoriert andere Kombinationen", () => {
    expect(handleGlobalShortcut(key("4"))).toBe(false);
    expect(handleGlobalShortcut(key("4", { ctrlKey: true, shiftKey: true }))).toBe(false);
    expect(handleGlobalShortcut(key("x", { ctrlKey: true }))).toBe(false);
  });
});
