export const VIEWS = ["today", "tasks", "events", "calendar", "notes", "links", "search", "archive", "settings"] as const;
export type ViewId = (typeof VIEWS)[number];

export class ShellStore {
  view = $state<ViewId>("today");
  /** Vorbelegung für die Suchansicht, z. B. aus der Eingabezeile. */
  searchQuery = $state("");

  navigate(view: ViewId): void {
    this.view = view;
  }
}

export const shell = new ShellStore();
