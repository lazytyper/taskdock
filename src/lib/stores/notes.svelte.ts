import type { NoteFilter, NoteSort } from "../bindings";

export type NoteListMode = "active" | "favorites" | "archive";
export type EditorMode = "edit" | "split" | "preview";

/** Ansichtszustand der Notizen; bleibt beim Wechsel zwischen Bereichen erhalten. */
export class NotesUiStore {
  selectedId = $state<string | null>(null);
  mode = $state<NoteListMode>("active");
  categoryId = $state<string | null>(null);
  tagId = $state<string | null>(null);
  sort = $state<NoteSort>("updated");
  quickFilter = $state("");
  editorMode = $state<EditorMode>("split");

  get filter(): NoteFilter {
    return {
      archived: this.mode === "archive",
      favorites_only: this.mode === "favorites",
      category_id: this.categoryId,
      tag_id: this.tagId,
      sort: this.sort,
      limit: null,
    };
  }
}

export const notesUi = new NotesUiStore();

/** Lokaler Schnellfilter über Titel, Vorschau und Tags (ohne Groß-/Kleinschreibung und Akzente). */
export function matchesQuickFilter(
  note: { title: string; preview: string; tag_names: string[] },
  query: string,
): boolean {
  const fold = (s: string) =>
    s
      .normalize("NFD")
      .replace(/\p{Diacritic}/gu, "")
      .toLowerCase();
  const terms = fold(query).split(/\s+/).filter(Boolean);
  if (terms.length === 0) return true;
  const haystack = fold(`${note.title} ${note.preview} ${note.tag_names.join(" ")}`);
  return terms.every((t) => haystack.includes(t));
}
