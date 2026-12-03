import type { ItemType } from "../bindings";
import { shell, type ViewId } from "./shell.svelte";

export interface FocusTarget {
  type: ItemType;
  id: string;
  /** Archivierte Notiz bzw. erledigte Aufgabe – Zielansicht zeigt dann das Archiv. */
  archived?: boolean;
}

const VIEW_FOR: Record<ItemType, ViewId> = {
  task: "tasks",
  event: "calendar",
  note: "notes",
  link: "links",
};

/**
 * Sprungziele zwischen Ansichten (z. B. Suchtreffer → Notiz). Die Zielansicht
 * holt sich ihr Ziel beim Mounten per `take()` ab.
 */
export class FocusStore {
  target = $state<FocusTarget | null>(null);
  /** Zähler; Suchansicht fokussiert ihr Eingabefeld, sobald er sich ändert. */
  searchFocusRequest = $state(0);

  open(target: FocusTarget): void {
    this.target = target;
    shell.navigate(VIEW_FOR[target.type]);
  }

  take(type: ItemType): FocusTarget | null {
    const target = this.target;
    if (target?.type !== type) return null;
    this.target = null;
    return target;
  }

  focusSearch(): void {
    shell.navigate("search");
    this.searchFocusRequest++;
  }
}

export const focus = new FocusStore();
