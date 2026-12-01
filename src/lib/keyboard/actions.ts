import type { ShortcutAction, ShortcutBinding_Serialize } from "../bindings";

export type ShortcutScope = "global" | "app";

export interface ShortcutActionInfo {
  action: ShortcutAction;
  scope: ShortcutScope;
  /** Muss mit `ShortcutAction::default_accelerator` im Backend übereinstimmen. */
  defaultAccelerator: string;
}

export const SHORTCUT_ACTIONS: readonly ShortcutActionInfo[] = [
  { action: "toggle_window", scope: "global", defaultAccelerator: "Ctrl+Space" },
  { action: "quick_capture", scope: "global", defaultAccelerator: "Ctrl+Alt+Space" },
  { action: "focus_search", scope: "app", defaultAccelerator: "Ctrl+F" },
  { action: "focus_capture", scope: "app", defaultAccelerator: "Ctrl+K" },
  { action: "new_entry", scope: "app", defaultAccelerator: "Ctrl+N" },
  { action: "goto_today", scope: "app", defaultAccelerator: "Ctrl+1" },
  { action: "goto_tasks", scope: "app", defaultAccelerator: "Ctrl+2" },
  { action: "goto_calendar", scope: "app", defaultAccelerator: "Ctrl+3" },
  { action: "goto_notes", scope: "app", defaultAccelerator: "Ctrl+4" },
];

export function defaultBindings(): ShortcutBinding_Serialize[] {
  return SHORTCUT_ACTIONS.map((a) => ({ action: a.action, accelerator: a.defaultAccelerator }));
}
