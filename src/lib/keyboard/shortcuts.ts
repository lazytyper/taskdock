import type { ShortcutAction } from "../bindings";
import { captureStore } from "../stores/capture.svelte";
import { focus } from "../stores/focus.svelte";
import { shell, type ViewId } from "../stores/shell.svelte";
import { keymap } from "./keymap.svelte";

const GOTO_VIEWS: Partial<Record<ShortcutAction, ViewId>> = {
  goto_today: "today",
  goto_tasks: "tasks",
  goto_calendar: "calendar",
  goto_notes: "notes",
};

const APP_ACTIONS: readonly ShortcutAction[] = [
  "focus_search",
  "focus_capture",
  "new_entry",
  "goto_today",
  "goto_tasks",
  "goto_calendar",
  "goto_notes",
];

/** Führt eine App-Aktion aus. */
export function runAppAction(action: ShortcutAction): void {
  const view = GOTO_VIEWS[action];
  if (view) {
    shell.navigate(view);
    return;
  }
  switch (action) {
    case "focus_search":
      focus.focusSearch();
      break;
    case "focus_capture":
      captureStore.focus();
      break;
    case "new_entry":
      captureStore.startNew();
      break;
    default:
      break;
  }
}

/**
 * Konfigurierbare Kürzel des Hauptfensters. Gibt `true` zurück, wenn das Ereignis
 * behandelt wurde.
 */
export function handleGlobalShortcut(event: KeyboardEvent): boolean {
  const action = keymap.find(event, APP_ACTIONS);
  if (!action) return false;
  runAppAction(action);
  return true;
}
