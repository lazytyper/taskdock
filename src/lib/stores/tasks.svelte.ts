import { commands } from "../bindings";
import { m } from "../i18n/index.svelte";
import { call, errorMessage, isTauri } from "../ipc/client";
import { onDomainChanged } from "../ipc/events";
import { inputFromDetail } from "../utils/taskInput";
import type { TaskDetail, UndoState, UpsertTaskInput } from "../utils/taskTypes";

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
  /** Bietet „Rückgängig“ an, solange der Eintrag oben auf dem Undo-Stapel liegt. */
  undoable: boolean;
}

const TOAST_MS = 6000;
const NO_UNDO: UndoState = { can_undo: false, can_redo: false, undo_label: null, redo_label: null };

/** Zustand und Schreibaktionen der Aufgabenverwaltung (gemeinsam für alle Ansichten). */
export class TasksStore {
  selectedId = $state<string | null>(null);
  /** Aufgabe, deren Titel gerade inline bearbeitet wird. */
  editingId = $state<string | null>(null);
  /** Aufgabe mit geöffnetem Detail-Editor. */
  expandedId = $state<string | null>(null);
  undoState = $state<UndoState>(NO_UNDO);
  toast = $state<Toast | null>(null);

  #toastSeq = 0;
  #toastTimer: ReturnType<typeof setTimeout> | undefined;

  init(): () => void {
    void this.refreshUndo();
    const stop = onDomainChanged(["task"], () => void this.refreshUndo());
    return () => {
      stop();
      clearTimeout(this.#toastTimer);
    };
  }

  async refreshUndo(): Promise<void> {
    if (!isTauri()) return;
    try {
      this.undoState = await call(() => commands.getUndoState());
    } catch {
      this.undoState = NO_UNDO;
    }
  }

  show(text: string, kind: Toast["kind"] = "info", undoable = false): void {
    clearTimeout(this.#toastTimer);
    this.toast = { id: ++this.#toastSeq, text, kind, undoable };
    this.#toastTimer = setTimeout(() => (this.toast = null), TOAST_MS);
  }

  dismissToast(): void {
    clearTimeout(this.#toastTimer);
    this.toast = null;
  }

  /** Führt eine Backend-Aktion aus und meldet Fehler als Hinweis statt sie zu werfen. */
  async run<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action();
    } catch (err) {
      this.show(errorMessage(err), "error");
      return undefined;
    }
  }

  select(id: string | null): void {
    this.selectedId = id;
  }

  startEditing(id: string): void {
    this.selectedId = id;
    this.editingId = id;
  }

  stopEditing(): void {
    this.editingId = null;
  }

  toggleExpanded(id: string): void {
    this.selectedId = id;
    this.expandedId = this.expandedId === id ? null : id;
  }

  async complete(id: string, title: string): Promise<void> {
    const result = await this.run(() => call(() => commands.completeTask(id)));
    if (!result) return;
    this.show(
      result.next_task ? m.tasks_toast_completed_next({ title }) : m.tasks_toast_completed({ title }),
      "info",
      true,
    );
  }

  async reopen(id: string): Promise<void> {
    if (await this.run(() => call(() => commands.reopenTask(id)))) this.show(m.tasks_toast_reopened(), "info", true);
  }

  async archive(id: string): Promise<void> {
    if (await this.run(() => call(() => commands.archiveTask(id)))) this.show(m.tasks_toast_archived(), "info", true);
  }

  async remove(id: string): Promise<void> {
    if (this.selectedId === id) this.selectedId = null;
    if (this.expandedId === id) this.expandedId = null;
    const result = await this.run(async () => {
      await call(() => commands.deleteTask(id));
      return true;
    });
    if (result) this.show(m.tasks_toast_deleted(), "info", true);
  }

  async duplicate(id: string): Promise<void> {
    const copy = await this.run(() => call(() => commands.duplicateTask(id)));
    if (copy) {
      this.selectedId = copy.id;
      this.show(m.tasks_toast_duplicated(), "info", true);
    }
  }

  /** Legt zusätzliche offene Instanzen für manuell gewählte Termine an. */
  async scheduleDates(id: string, dates: string[]): Promise<TaskDetail[] | undefined> {
    const cleaned = [...new Set(dates.map((d) => d.trim()).filter((d) => /^\d{4}-\d{2}-\d{2}$/.test(d)))];
    if (cleaned.length === 0) return [];
    const created = await this.run(() => call(() => commands.scheduleTaskDates(id, cleaned)));
    if (created) {
      this.show(m.tasks_toast_dates_scheduled({ count: created.length }), "info", true);
    }
    return created;
  }

  async setPinned(id: string, pinned: boolean): Promise<void> {
    await this.run(() => call(() => commands.setTaskPinned(id, pinned)));
  }

  async getDetail(id: string): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.getTask(id)));
  }

  async saveInput(id: string, input: UpsertTaskInput): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.updateTask(id, input)));
  }

  /** Lädt den aktuellen Stand, ändert einzelne Felder und speichert den Gesamtzustand. */
  async patch(id: string, change: (input: UpsertTaskInput) => void): Promise<TaskDetail | undefined> {
    return this.run(async () => {
      const detail = await call(() => commands.getTask(id));
      const input = inputFromDetail(detail);
      change(input);
      return call(() => commands.updateTask(id, input));
    });
  }

  async rename(id: string, title: string): Promise<boolean> {
    const trimmed = title.trim();
    if (trimmed === "") return false;
    return (await this.patch(id, (input) => (input.title = trimmed))) !== undefined;
  }

  async reorder(id: string, prevId: string | null, nextId: string | null): Promise<void> {
    await this.run(() => call(() => commands.reorderTask(id, prevId, nextId)));
  }

  async addSubtask(taskId: string, title: string): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.addSubtask(taskId, title)));
  }

  async setSubtaskDone(subtaskId: string, done: boolean): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.updateSubtask(subtaskId, null, done)));
  }

  async renameSubtask(subtaskId: string, title: string): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.updateSubtask(subtaskId, title, null)));
  }

  async deleteSubtask(subtaskId: string): Promise<TaskDetail | undefined> {
    return this.run(() => call(() => commands.deleteSubtask(subtaskId)));
  }

  async undo(): Promise<void> {
    const outcome = await this.run(() => call(() => commands.undoLastChange()));
    if (outcome) this.show(m.tasks_toast_undone({ label: outcome.label }));
    else if (outcome === null) this.show(m.tasks_toast_nothing_to_undo());
  }

  async redo(): Promise<void> {
    const outcome = await this.run(() => call(() => commands.redoLastChange()));
    if (outcome) this.show(m.tasks_toast_redone({ label: outcome.label }));
    else if (outcome === null) this.show(m.tasks_toast_nothing_to_redo());
  }
}

export const tasksStore = new TasksStore();
