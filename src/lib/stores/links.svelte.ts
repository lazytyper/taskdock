import type { LinkCategory, LinkFilter, LinkSort } from "../bindings";

export type LinkListMode = "all" | "favorites";

/** Ansichtszustand der Linksammlung. */
export class LinksUiStore {
  selectedId = $state<string | null>(null);
  mode = $state<LinkListMode>("all");
  category = $state<LinkCategory | null>(null);
  tagId = $state<string | null>(null);
  sort = $state<LinkSort>("updated");
  /** Wird an das Backend als FTS-Query geschickt. */
  query = $state("");
  /** Lokaler Schnellfilter zusätzlich zur FTS-Suche. */
  quickFilter = $state("");
  /** Formular für neuen Link geöffnet. */
  creating = $state(false);

  get filter(): LinkFilter {
    return {
      favorites_only: this.mode === "favorites",
      category: this.category,
      tag_id: this.tagId,
      query: this.query.trim() ? this.query.trim() : null,
      sort: this.sort,
      limit: null,
    };
  }
}

export const linksUi = new LinksUiStore();

export function matchesLinkQuickFilter(
  link: { title: string; url: string; description: string; tag_names: string[] },
  query: string,
): boolean {
  const fold = (s: string) =>
    s
      .normalize("NFD")
      .replace(/\p{Diacritic}/gu, "")
      .toLowerCase();
  const terms = fold(query).split(/\s+/).filter(Boolean);
  if (terms.length === 0) return true;
  const haystack = fold(`${link.title} ${link.url} ${link.description} ${link.tag_names.join(" ")}`);
  return terms.every((t) => haystack.includes(t));
}
