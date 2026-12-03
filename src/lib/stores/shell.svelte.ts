import type { TaskFilterId } from "../utils/taskFilters";

export const VIEWS = ["today", "tasks", "events", "calendar", "notes", "links", "search", "archive", "settings"] as const;
export type ViewId = (typeof VIEWS)[number];

export class ShellStore {
  view = $state<ViewId>("today");
  /** Vorbelegung für die Suchansicht, z. B. aus der Eingabezeile. */
  searchQuery = $state("");
  /** Einmalige Vorbelegung des Aufgaben-Filters (z. B. Sprung von Heute → Erledigt). */
  #pendingTasksFilter: TaskFilterId | null = null;

  navigate(view: ViewId): void {
    this.view = view;
  }

  /** Öffnet die Aufgabenansicht mit gesetztem Filter. */
  openTasks(filter: TaskFilterId): void {
    this.#pendingTasksFilter = filter;
    this.navigate("tasks");
  }

  takeTasksFilter(): TaskFilterId | null {
    const filter = this.#pendingTasksFilter;
    this.#pendingTasksFilter = null;
    return filter;
  }
}

export const shell = new ShellStore();
