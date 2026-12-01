<script lang="ts">
  import type { TaskSummary } from "../../bindings";
  import { formatDate, formatDay, m } from "../../i18n/index.svelte";
  import { priorityLabel } from "../../i18n/labels";

  let { task }: { task: TaskSummary } = $props();

  const done = $derived(task.status === "done" || task.status === "canceled");
  const priorityColor = ["", "bg-sky-500", "bg-amber-500", "bg-red-500"];
</script>

<li class="flex items-center gap-3 border-b border-border py-2 last:border-b-0">
  <span
    class="size-4 shrink-0 rounded-full border-2 {done ? 'border-accent bg-accent' : 'border-fg-muted'}"
    aria-hidden="true"
  ></span>
  <div class="min-w-0 flex-1">
    <p class="truncate {done ? 'text-fg-muted line-through' : ''}">{task.title}</p>
    <p class="flex flex-wrap gap-2 text-xs text-fg-muted">
      {#if task.scheduled_date}<span>{formatDay(task.scheduled_date)}</span>{/if}
      {#if task.due_at}
        <span>
          {task.due_is_all_day
            ? formatDate(task.due_at, { dateStyle: "medium" })
            : formatDate(task.due_at, { dateStyle: "medium", timeStyle: "short" })}
        </span>
      {/if}
      {#if task.subtasks_total > 0}
        <span>{m.tasks_subtasks({ done: task.subtasks_done, total: task.subtasks_total })}</span>
      {/if}
    </p>
  </div>
  {#if task.priority > 0}
    <span class="flex items-center gap-1 text-xs text-fg-muted" title={m.token_priority()}>
      <span class="size-2 rounded-full {priorityColor[task.priority]}"></span>
      {priorityLabel(task.priority)}
    </span>
  {/if}
</li>
