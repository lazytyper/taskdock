<script lang="ts">
  import Archive from "@lucide/svelte/icons/archive";
  import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Copy from "@lucide/svelte/icons/copy";
  import GripVertical from "@lucide/svelte/icons/grip-vertical";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Pin from "@lucide/svelte/icons/pin";
  import Repeat from "@lucide/svelte/icons/repeat";
  import SquarePen from "@lucide/svelte/icons/square-pen";
  import Trash2 from "@lucide/svelte/icons/trash-2";
    import { formatDate, formatDay, m } from "../../i18n/index.svelte";
  import { priorityLabel } from "../../i18n/labels";
  import { captureStore } from "../../stores/capture.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import { isClosed, isOverdue } from "../../utils/taskFilters";
  import type { TaskSummary } from "../../utils/taskTypes";
  import type { DragState } from "./dragState";
  import TaskEditor from "./TaskEditor.svelte";

  let { task, now = new Date(), drag }: { task: TaskSummary; now?: Date; drag?: DragState } = $props();

  const done = $derived(isClosed(task));
  const overdue = $derived(isOverdue(task, now));
  const selected = $derived(tasksStore.selectedId === task.id);
  const editing = $derived(tasksStore.editingId === task.id);
  const expanded = $derived(tasksStore.expandedId === task.id);
  const priorityColor = ["", "bg-sky-500", "bg-amber-500", "bg-red-500"];

  let draftTitle = $state("");
  let titleInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (editing) {
      draftTitle = task.title;
      queueMicrotask(() => {
        titleInput?.focus();
        titleInput?.select();
      });
    }
  });

  async function commitTitle() {
    if (!editing) return;
    tasksStore.stopEditing();
    if (draftTitle.trim() !== "" && draftTitle.trim() !== task.title) await tasksStore.rename(task.id, draftTitle);
  }

  function onTitleKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      void commitTitle();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      tasksStore.stopEditing();
    }
  }

  function onRowKeydown(event: KeyboardEvent) {
    if (event.target !== event.currentTarget || event.ctrlKey || event.metaKey) return;
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      drag?.onmove(event.key === "ArrowUp" ? -1 : 1);
    } else if (event.key === " ") {
      event.preventDefault();
      void toggleDone();
    } else if (event.key === "Enter") {
      event.preventDefault();
      tasksStore.toggleExpanded(task.id);
    } else if (event.key === "Delete") {
      event.preventDefault();
      void tasksStore.remove(task.id);
    }
  }

  function toggleDone() {
    return done ? tasksStore.reopen(task.id) : tasksStore.complete(task.id, task.title);
  }

  const actionClass =
    "rounded p-1 text-fg-muted hover:bg-surface-muted hover:text-fg focus-visible:opacity-100";
</script>

<li
  data-task-id={task.id}
  class="relative border-b border-border last:border-b-0 {drag?.dragging ? 'opacity-40' : ''}"
  ondragover={drag?.onover}
  ondrop={drag?.ondrop}
>
  {#if drag?.over === "before"}<span class="absolute inset-x-0 -top-px h-0.5 bg-accent"></span>{/if}
  {#if drag?.over === "after"}<span class="absolute inset-x-0 -bottom-px h-0.5 bg-accent"></span>{/if}

  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    role="group"
    tabindex="0"
    aria-label={task.title}
    onfocus={() => tasksStore.select(task.id)}
    onclick={() => tasksStore.select(task.id)}
    onkeydown={onRowKeydown}
    class="group flex items-center gap-2 rounded-md px-2 py-2 outline-none focus-visible:ring-2 focus-visible:ring-accent
      {selected ? 'bg-accent-soft/50' : ''} {overdue ? 'border-l-2 border-danger bg-danger-soft/40' : 'border-l-2 border-transparent'}"
  >
    {#if drag?.enabled}
      <span
        draggable="true"
        role="presentation"
        ondragstart={drag.onstart}
        ondragend={drag.onend}
        class="cursor-grab text-fg-muted"
        title={m.tasks_drag_handle()}
      >
        <GripVertical size={14} />
      </span>
    {/if}

    <button
      type="button"
      role="checkbox"
      aria-checked={done}
      aria-label={done ? m.tasks_action_reopen() : m.tasks_action_complete()}
      title={done ? m.tasks_action_reopen() : m.tasks_action_complete()}
      onclick={(event) => {
        event.stopPropagation();
        void toggleDone();
      }}
      class="inline-flex size-[18px] shrink-0 items-center justify-center rounded-full border-2
        {done ? 'border-accent bg-accent text-accent-contrast' : overdue ? 'border-danger' : 'border-fg-muted hover:border-accent'}"
    >
      {#if done}<Check size={11} strokeWidth={3} />{/if}
    </button>

    <div class="min-w-0 flex-1">
      {#if editing}
        <input
          bind:this={titleInput}
          bind:value={draftTitle}
          onkeydown={onTitleKeydown}
          onblur={commitTitle}
          aria-label={m.tasks_editor_title()}
          class="h-7 w-full rounded border border-accent bg-surface px-1.5 text-sm outline-none"
        />
      {:else}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <p
          ondblclick={() => tasksStore.startEditing(task.id)}
          class="flex items-center gap-1.5 truncate {done ? 'text-fg-muted line-through' : ''}"
        >
          {#if task.pinned}<Pin size={12} class="shrink-0 text-accent" aria-label={m.tasks_action_unpin()} />{/if}
          <span class="truncate">{task.title}</span>
        </p>
      {/if}
      <p class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-fg-muted">
        {#if overdue}<span class="font-medium text-danger">{m.tasks_overdue()}</span>{/if}
        {#if task.scheduled_date}
          <span class={overdue ? "text-danger" : ""}>
            {formatDay(task.scheduled_date, { weekday: "short", day: "numeric", month: "short" })}
            {#if task.due_at && !task.due_is_all_day}{formatDate(task.due_at, { timeStyle: "short" })}{/if}
          </span>
        {:else if task.due_at}
          <span class={overdue ? "text-danger" : ""}>
            {formatDate(task.due_at, task.due_is_all_day ? { dateStyle: "medium" } : { dateStyle: "medium", timeStyle: "short" })}
          </span>
        {:else if !done}
          <button
            type="button"
            class="rounded px-1 text-accent hover:underline"
            title={m.tasks_assign_due()}
            onclick={(event) => {
              event.stopPropagation();
              tasksStore.selectedId = task.id;
              tasksStore.expandedId = task.id;
            }}
          >
            {m.tasks_assign_due()}
          </button>
        {/if}
        {#if task.is_recurring}
          <span class="inline-flex items-center gap-0.5" title={m.tasks_recurring()}>
            <Repeat size={11} />
          </span>
        {/if}
        {#if task.subtasks_total > 0}
          <span>{m.tasks_subtasks({ done: task.subtasks_done, total: task.subtasks_total })}</span>
        {/if}
        {#if task.category}
          <span class="inline-flex items-center gap-1">
            <span class="size-2 rounded-full" style:background-color={task.category.color ?? "var(--color-fg-muted)"}></span>
            {task.category.name}
          </span>
        {/if}
        {#each task.tags as tag (tag.id)}<span>#{tag.name}</span>{/each}
      </p>
    </div>

    {#if task.priority > 0}
      <span class="flex items-center gap-1 text-xs text-fg-muted" title={m.tasks_editor_priority()}>
        <span class="size-2 rounded-full {priorityColor[task.priority]}"></span>
        {priorityLabel(task.priority)}
      </span>
    {/if}

    <div class="flex items-center opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
      {#if !done}
        <button
          type="button"
          class={actionClass}
          title={task.pinned ? m.tasks_action_unpin() : m.tasks_action_pin()}
          aria-label={task.pinned ? m.tasks_action_unpin() : m.tasks_action_pin()}
          onclick={() => tasksStore.setPinned(task.id, !task.pinned)}
        >
          <Pin size={14} />
        </button>
        <button
          type="button"
          class={actionClass}
          title={m.tasks_action_rename()}
          aria-label={m.tasks_action_rename()}
          onclick={() => tasksStore.startEditing(task.id)}
        >
          <Pencil size={14} />
        </button>
        <button
          type="button"
          class={actionClass}
          title={m.tasks_action_edit_in_bar()}
          aria-label={m.tasks_action_edit_in_bar()}
          onclick={() => captureStore.startEdit(task.id, task.title)}
        >
          <SquarePen size={14} />
        </button>
      {/if}
      <button
        type="button"
        class={actionClass}
        title={m.tasks_action_duplicate()}
        aria-label={m.tasks_action_duplicate()}
        onclick={() => tasksStore.duplicate(task.id)}
      >
        <Copy size={14} />
      </button>
      {#if done}
        <button
          type="button"
          class={actionClass}
          title={m.tasks_action_restore()}
          aria-label={m.tasks_action_restore()}
          onclick={() => tasksStore.reopen(task.id)}
        >
          <ArchiveRestore size={14} />
        </button>
      {:else}
        <button
          type="button"
          class={actionClass}
          title={m.tasks_action_archive()}
          aria-label={m.tasks_action_archive()}
          onclick={() => tasksStore.archive(task.id)}
        >
          <Archive size={14} />
        </button>
      {/if}
      <button
        type="button"
        class={actionClass}
        title={m.tasks_action_delete()}
        aria-label={m.tasks_action_delete()}
        onclick={() => tasksStore.remove(task.id)}
      >
        <Trash2 size={14} />
      </button>
    </div>
    <button
      type="button"
      class={actionClass}
      title={m.tasks_action_details()}
      aria-label={m.tasks_action_details()}
      aria-expanded={expanded}
      onclick={(event) => {
        event.stopPropagation();
        tasksStore.toggleExpanded(task.id);
      }}
    >
      {#if expanded}<ChevronDown size={16} />{:else}<ChevronRight size={16} />{/if}
    </button>
  </div>

  {#if expanded}
    <TaskEditor taskId={task.id} onclose={() => tasksStore.toggleExpanded(task.id)} />
  {/if}
</li>
