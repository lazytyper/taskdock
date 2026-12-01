<script lang="ts">
  import type { TaskSort } from "../../bindings";
  import { m } from "../../i18n/index.svelte";
  import { TASK_FILTERS, type TaskFilterId } from "../../utils/taskFilters";

  interface Props {
    filter: TaskFilterId;
    counts: Record<TaskFilterId, number>;
    sort: TaskSort;
    onfilter: (filter: TaskFilterId) => void;
    onsort: (sort: TaskSort) => void;
  }

  let { filter, counts, sort, onfilter, onsort }: Props = $props();

  function label(id: TaskFilterId): string {
    switch (id) {
      case "all":
        return m.tasks_filter_all();
      case "today":
        return m.tasks_filter_today();
      case "tomorrow":
        return m.tasks_filter_tomorrow();
      case "week":
        return m.tasks_filter_week();
      case "overdue":
        return m.tasks_filter_overdue();
      case "no_date":
        return m.tasks_filter_no_date();
      case "high":
        return m.tasks_filter_high();
      case "done":
        return m.tasks_filter_done();
    }
  }
</script>

<div class="mb-3 flex flex-wrap items-center gap-2">
  <div role="group" aria-label={m.tasks_filter_label()} class="flex flex-wrap gap-1">
    {#each TASK_FILTERS as id (id)}
      <button
        type="button"
        aria-pressed={filter === id}
        onclick={() => onfilter(id)}
        class="rounded-full border px-3 py-1 text-xs transition-colors
          {filter === id
          ? 'border-accent bg-accent-soft font-medium text-accent'
          : 'border-border text-fg-muted hover:bg-surface-muted'}
          {id === 'overdue' && counts.overdue > 0 && filter !== id ? 'text-danger' : ''}"
      >
        {label(id)}
        <span class="ml-0.5 tabular-nums opacity-70">{counts[id]}</span>
      </button>
    {/each}
  </div>
  <div role="group" aria-label={m.tasks_sort_label()} class="ml-auto flex items-center gap-1 text-xs">
    <span class="text-fg-muted">{m.tasks_sort_label()}:</span>
    {#each ["smart", "manual"] as const as option (option)}
      <button
        type="button"
        aria-pressed={sort === option}
        onclick={() => onsort(option)}
        class="rounded-md px-2 py-1 {sort === option ? 'bg-surface-muted font-medium text-fg' : 'text-fg-muted hover:bg-surface-muted'}"
      >
        {option === "smart" ? m.tasks_sort_smart() : m.tasks_sort_manual()}
      </button>
    {/each}
  </div>
</div>
