import type { ShortcutAction } from "../bindings";
import { i18n } from "../i18n/index.svelte";
import { settings } from "../stores/settings.svelte";
import { formatAccelerator, matchesAccelerator } from "./accelerator";

/** Aktuelle Belegung der Tastenkürzel aus den Einstellungen. */
export class Keymap {
  accelerator(action: ShortcutAction): string | null {
    return settings.value.shortcuts.find((b) => b.action === action)?.accelerator ?? null;
  }

  matches(event: KeyboardEvent, action: ShortcutAction): boolean {
    return matchesAccelerator(event, this.accelerator(action));
  }

  /** Lesbare Darstellung für Hinweise (leer, wenn deaktiviert). */
  label(action: ShortcutAction): string {
    return formatAccelerator(this.accelerator(action), i18n.locale);
  }

  /** Erste App-Aktion unter den angegebenen, die zum Ereignis passt. */
  find(event: KeyboardEvent, actions: readonly ShortcutAction[]): ShortcutAction | null {
    return actions.find((a) => this.matches(event, a)) ?? null;
  }
}

export const keymap = new Keymap();
