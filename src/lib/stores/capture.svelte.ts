import { commands, type ItemType } from "../bindings";
import { m } from "../i18n/index.svelte";
import { call, errorMessage } from "../ipc/client";
import { browserTimeZone } from "../utils/taskInput";

export interface CaptureEdit {
  id: string;
  title: string;
}

/** Brücke zwischen Ansichten und Eingabezeile (Fokus, Bearbeiten bestehender Aufgaben). */
export class CaptureStore {
  /** Zähler, den die Eingabezeile beobachtet, um sich zu fokussieren. */
  focusRequest = $state(0);
  /** Vorbelegter Text samt Zähler, damit gleicher Text erneut gesetzt werden kann. */
  prefill = $state<{ seq: number; text: string } | null>(null);
  editing = $state<CaptureEdit | null>(null);
  error = $state<string | null>(null);
  /** Manuelle / nav-gesteuerte Typwahl; `null` = Parser-Heuristik. */
  typeOverride = $state<ItemType | null>(null);

  #seq = 0;

  focus(): void {
    this.focusRequest += 1;
  }

  setTypeOverride(type: ItemType | null): void {
    this.typeOverride = type;
  }

  /** Neue Eingabe starten (Strg+N): leere Zeile, ggf. laufende Bearbeitung verwerfen. */
  startNew(): void {
    this.editing = null;
    this.prefill = { seq: ++this.#seq, text: "" };
    this.focus();
  }

  async startEdit(id: string, title: string): Promise<void> {
    try {
      const text = await call(() => commands.getTaskInputLine(id, browserTimeZone()));
      this.editing = { id, title };
      this.prefill = { seq: ++this.#seq, text };
      this.error = null;
      this.focus();
    } catch (err) {
      this.error = m.error_generic({ message: errorMessage(err) });
    }
  }

  cancelEdit(): void {
    this.editing = null;
  }
}

export const captureStore = new CaptureStore();
