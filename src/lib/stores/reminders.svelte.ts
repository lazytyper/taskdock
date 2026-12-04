import { commands, events, type ReminderDto } from "../bindings";
import { call, errorMessage, isTauri } from "../ipc/client";
import { playReminderTone } from "../utils/sounds";
import { focus } from "./focus.svelte";
import { settings } from "./settings.svelte";

export interface ActiveReminder {
  reminder: ReminderDto;
  missed: boolean;
}

/** Offene Erinnerungen als Banner: beim Start verpasste plus live ausgelöste (Aufgaben und Termine). */
export class RemindersStore {
  items = $state<ActiveReminder[]>([]);
  error = $state<string | null>(null);

  start(): () => void {
    if (!isTauri()) return () => {};
    let disposed = false;
    let unlisten: (() => void) | null = null;

    void events.reminderTriggered
      .listen((event) => this.#add(event.payload.reminder, false))
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    void call(() => commands.listMissedReminders())
      .then((missed) => {
        for (const reminder of missed) this.#add(reminder, true);
      })
      .catch((err) => (this.error = errorMessage(err)));

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  #add(reminder: ReminderDto, missed: boolean): void {
    const rest = this.items.filter((i) => i.reminder.id !== reminder.id);
    this.items = [...rest, { reminder, missed }].sort((a, b) => a.reminder.trigger_at.localeCompare(b.reminder.trigger_at));
    // Nur live ausgelöste Erinnerungen tönt; verpasste beim Start bleiben stumm.
    if (!missed && settings.value.sound_enabled) void playReminderTone();
  }

  #remove(id: string): void {
    this.items = this.items.filter((i) => i.reminder.id !== id);
  }

  async snooze(reminder: ReminderDto, minutes: number): Promise<void> {
    this.#remove(reminder.id);
    try {
      await call(() => commands.snoozeReminder(reminder.id, minutes));
    } catch (err) {
      this.error = errorMessage(err);
    }
  }

  async dismiss(reminder: ReminderDto): Promise<void> {
    this.#remove(reminder.id);
    try {
      await call(() => commands.dismissReminder(reminder.id));
    } catch (err) {
      this.error = errorMessage(err);
    }
  }

  async dismissAll(): Promise<void> {
    await Promise.all(this.items.map((i) => this.dismiss(i.reminder)));
  }

  /** Springt zum zugehörigen Termin bzw. zur Aufgabe und quittiert die Erinnerung. */
  async open(reminder: ReminderDto): Promise<void> {
    if (reminder.item_type === "event") {
      focus.open({ type: "event", id: reminder.item_id });
    } else if (reminder.item_type === "task") {
      focus.open({ type: "task", id: reminder.item_id });
    }
    await this.dismiss(reminder);
  }
}

export const reminders = new RemindersStore();
