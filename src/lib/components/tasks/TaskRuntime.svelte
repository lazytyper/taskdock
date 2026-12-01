<script lang="ts">
  import { captureStore } from "../../stores/capture.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import TaskToast from "./TaskToast.svelte";

  $effect(() => tasksStore.init());

  function isTextTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
  }

  /** Globale Aufgaben-Kürzel; Undo/Redo überlässt Textfeldern ihr eigenes Verhalten. */
  function onKeydown(event: KeyboardEvent) {
    const mod = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (mod && !event.altKey && key === "n" && !event.shiftKey) {
      event.preventDefault();
      captureStore.startNew();
    } else if (mod && !event.altKey && key === "z" && !isTextTarget(event.target)) {
      event.preventDefault();
      void (event.shiftKey ? tasksStore.redo() : tasksStore.undo());
    } else if (mod && !event.altKey && key === "y" && !isTextTarget(event.target)) {
      event.preventDefault();
      void tasksStore.redo();
    } else if (event.key === "F2" && tasksStore.selectedId && !isTextTarget(event.target)) {
      event.preventDefault();
      tasksStore.startEditing(tasksStore.selectedId);
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<TaskToast />
