import { focus } from "../stores/focus.svelte";
import { shell, type ViewId } from "../stores/shell.svelte";

/** Strg+Ziffer → Bereich. Weitere Bereiche (z. B. Strg+1–3) hier ergänzen. */
const CTRL_DIGIT_VIEWS: Partial<Record<string, ViewId>> = {
  "1": "today",
  "2": "tasks",
  "4": "notes",
};

/**
 * Globale Tastenkürzel des Hauptfensters. Gibt `true` zurück, wenn das Ereignis
 * behandelt wurde.
 */
export function handleGlobalShortcut(event: KeyboardEvent): boolean {
  const ctrl = event.ctrlKey || event.metaKey;
  if (!ctrl || event.altKey || event.shiftKey) return false;
  const view = CTRL_DIGIT_VIEWS[event.key];
  if (view) {
    shell.navigate(view);
    return true;
  }
  if (event.key.toLowerCase() === "f") {
    focus.focusSearch();
    return true;
  }
  return false;
}
