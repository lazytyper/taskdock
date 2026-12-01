<script lang="ts">
  import type { TaskSummary } from "../../utils/taskTypes";
  import { tasksStore } from "../../stores/tasks.svelte";
  import type { DragState } from "./dragState";
  import TaskRow from "./TaskRow.svelte";

  interface Props {
    tasks: TaskSummary[];
    /** Verschieben nur im manuellen Modus, sonst bestimmt die Sortierung die Reihenfolge. */
    reorderable?: boolean;
    now?: Date;
  }

  let { tasks, reorderable = false, now = new Date() }: Props = $props();

  let dragId = $state<string | null>(null);
  let overId = $state<string | null>(null);
  let overPos = $state<"before" | "after">("before");
  let listElement: HTMLUListElement | undefined = $state();

  function position(event: DragEvent): "before" | "after" {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return event.clientY < rect.top + rect.height / 2 ? "before" : "after";
  }

  async function moveTo(id: string, targetId: string, pos: "before" | "after") {
    if (id === targetId) return;
    const rest = tasks.filter((t) => t.id !== id);
    const targetIndex = rest.findIndex((t) => t.id === targetId);
    if (targetIndex < 0) return;
    const insertAt = pos === "before" ? targetIndex : targetIndex + 1;
    await tasksStore.reorder(id, rest[insertAt - 1]?.id ?? null, rest[insertAt]?.id ?? null);
  }

  async function moveBy(id: string, direction: -1 | 1) {
    const index = tasks.findIndex((t) => t.id === id);
    const target = tasks[index + direction];
    if (index < 0 || !target) return;
    await moveTo(id, target.id, direction === -1 ? "before" : "after");
    requestAnimationFrame(() => listElement?.querySelector<HTMLElement>(`[data-task-id="${id}"] [role="group"]`)?.focus());
  }

  function resetDrag() {
    dragId = null;
    overId = null;
  }

  function dragFor(task: TaskSummary): DragState {
    return {
      enabled: reorderable,
      dragging: dragId === task.id,
      over: overId === task.id && dragId !== task.id ? overPos : null,
      onstart: (event) => {
        dragId = task.id;
        event.dataTransfer?.setData("text/plain", task.id);
        if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
        const row = (event.currentTarget as HTMLElement).closest("li");
        if (row) event.dataTransfer?.setDragImage(row, 16, 16);
      },
      onover: (event) => {
        if (dragId === null) return;
        event.preventDefault();
        overId = task.id;
        overPos = position(event);
      },
      ondrop: (event) => {
        if (dragId === null) return;
        event.preventDefault();
        const id = dragId;
        const pos = position(event);
        resetDrag();
        void moveTo(id, task.id, pos);
      },
      onend: resetDrag,
      onmove: (direction) => void moveBy(task.id, direction),
    };
  }
</script>

<ul bind:this={listElement}>
  {#each tasks as task (task.id)}
    <TaskRow {task} {now} drag={dragFor(task)} />
  {/each}
</ul>
