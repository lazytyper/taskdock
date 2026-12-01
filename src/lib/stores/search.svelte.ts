import type { ItemType, SearchFilter, SearchSort } from "../bindings";
import { rangeFor, type RangePreset } from "../utils/search-range";

/** Filterzustand der globalen Suche; bleibt beim Wechsel zwischen Bereichen erhalten. */
export class SearchStore {
  types = $state<ItemType[]>([]);
  range = $state<RangePreset>("any");
  customFrom = $state("");
  customTo = $state("");
  sort = $state<SearchSort>("relevance");
  includeArchived = $state(true);

  toggleType(type: ItemType): void {
    this.types = this.types.includes(type) ? this.types.filter((t) => t !== type) : [...this.types, type];
  }

  filter(now: Date): SearchFilter {
    return {
      item_types: this.types.length > 0 ? [...this.types] : null,
      ...rangeFor(this.range, now, this.customFrom, this.customTo),
      include_archived: this.includeArchived,
      sort: this.sort,
      limit: null,
    };
  }

  reset(): void {
    this.types = [];
    this.range = "any";
    this.customFrom = "";
    this.customTo = "";
    this.sort = "relevance";
    this.includeArchived = true;
  }
}

export const searchUi = new SearchStore();
