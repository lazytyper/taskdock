<script lang="ts">
  import { commands, type TaskSort } from "../bindings";
  import TaskFilterBar from "../components/tasks/TaskFilterBar.svelte";
  import TaskList from "../components/tasks/TaskList.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { focus } from "../stores/focus.svelte";
  import { Resource } from "../stores/resource.svelte";
  import { settings } from "../stores/settings.svelte";
  import { shell } from "../stores/shell.svelte";
  import { tasksStore } from "../stores/tasks.svelte";
  import { countByFilter, filterTasks, type TaskFilterId } from "../utils/taskFilters";

  const SORT_KEY = "taskdock.tasks.sort";

  function storedSort(): TaskSort {
    try {
      return localStorage.getItem(SORT_KEY) === "manual" ? "manual" : "smart";
    } catch {
      return "smart";
    }
  }

  const jump = focus.take("task");
  let filter = $state<TaskFilterId>(jump?.archived ? "done" : (shell.takeTasksFilter() ?? "all"));
  let sort = $state<TaskSort>(storedSort());
  let now = $state(new Date());

  const open = new Resource(
    () => call(() => commands.listTasks({ scope: "open", scheduled_until: null, due_before: null, limit: null, sort, category_id: null, tag: null })),
    ["task"],
  );
  const closed = new Resource(
    () => call(() => commands.listTasks({ scope: "closed", scheduled_until: null, due_before: null, limit: 200, sort: null, category_id: null, tag: null })),
    ["task"],
  );

  $effect(() => open.start());
  $effect(() => closed.start());
  $effect(() => {
    void sort;
    void open.reload();
  });
  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 60_000);
    return () => clearInterval(timer);
  });

  const all = $derived([...(open.data ?? []), ...(closed.data ?? [])]);
  const weekStart = $derived(settings.value.week_start);
  const visible = $derived(filterTasks(all, filter, now, weekStart));
  const counts = $derived(countByFilter(all, now, weekStart));

  // Sprung aus Suche/Notiz: Aufgabe markieren, Details öffnen und ins Bild holen.
  let pendingJump = jump?.id ?? null;
  $effect(() => {
    if (pendingJump === null || !visible.some((task) => task.id === pendingJump)) return;
    const id = pendingJump;
    pendingJump = null;
    tasksStore.selectedId = id;
    tasksStore.expandedId = id;
    queueMicrotask(() => {
      const row = document.querySelector<HTMLElement>(`[data-task-id="${id}"]`);
      row?.scrollIntoView({ block: "center" });
      row?.querySelector<HTMLElement>('[role="group"]')?.focus();
    });
  });

  function setSort(next: TaskSort) {
    sort = next;
    try {
      localStorage.setItem(SORT_KEY, next);
    } catch {
      // Speichern der Sortierung ist optional.
    }
  }
</script>

<ViewHeader title={m.tasks_heading()} subtitle={m.tasks_shortcut_hint()} />

<TaskFilterBar {filter} {counts} {sort} onfilter={(next) => (filter = next)} onsort={setSort} />

<Panel>
  {#if !open.backendAvailable}
    <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
  {:else if open.error}
    <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
      {m.error_generic({ message: open.error })}
    </p>
  {:else if open.data === null}
    <p class="text-sm text-fg-muted">{m.loading()}</p>
  {:else if visible.length === 0}
    <p class="text-sm text-fg-muted">{all.length === 0 ? m.tasks_empty() : m.tasks_empty_filter()}</p>
  {:else}
    <TaskList tasks={visible} {now} reorderable={sort === "manual" && filter !== "done"} />
    {#if sort === "smart" && filter !== "done"}
      <p class="mt-2 text-xs text-fg-muted">{m.tasks_sort_manual_hint()}</p>
    {/if}
  {/if}
</Panel>
