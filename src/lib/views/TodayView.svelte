<script lang="ts">
  import { commands } from "../bindings";
  import EventRow from "../components/calendar/EventRow.svelte";
  import TaskList from "../components/tasks/TaskList.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { formatDate, m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";
  import { shell } from "../stores/shell.svelte";
  import { addDays, startOfLocalDay, toLocalDateString, toUtcIso } from "../utils/dates";
  import { isCompletedOnDay, isOverdue } from "../utils/taskFilters";

  let now = $state(new Date());
  const todayKey = $derived(toLocalDateString(now));

  const tasks = new Resource(
    () =>
      call(() =>
        commands.listTasks({
          scope: "open",
          scheduled_until: toLocalDateString(new Date()),
          due_before: toUtcIso(addDays(startOfLocalDay(new Date()), 1)),
          limit: null,
          sort: null,
          category_id: null,
          tag: null,
        }),
      ),
    ["task"],
  );
  const closed = new Resource(
    () =>
      call(() =>
        commands.listTasks({
          scope: "closed",
          scheduled_until: null,
          due_before: null,
          limit: 200,
          sort: null,
          category_id: null,
          tag: null,
        }),
      ),
    ["task"],
  );
  const events = new Resource(
    () => {
      const start = startOfLocalDay(new Date());
      return call(() => commands.listEventsInRange(toUtcIso(start), toUtcIso(addDays(start, 1))));
    },
    ["event"],
  );

  $effect(() => tasks.start());
  $effect(() => closed.start());
  $effect(() => events.start());
  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 60_000);
    return () => clearInterval(timer);
  });

  const overdue = $derived((tasks.data ?? []).filter((task) => isOverdue(task, now)));
  const today = $derived((tasks.data ?? []).filter((task) => !isOverdue(task, now)));
  const doneToday = $derived((closed.data ?? []).filter((task) => isCompletedOnDay(task, todayKey)));
</script>

<ViewHeader title={m.today_heading()} subtitle={formatDate(now, { dateStyle: "full" })} />

<div class="grid gap-4 lg:grid-cols-2">
  <div class="grid content-start gap-4">
    {#if overdue.length > 0}
      <Panel title={m.tasks_section_overdue()}>
        <TaskList tasks={overdue} {now} />
      </Panel>
    {/if}
    <Panel title={m.tasks_section_today()}>
      <ResourceState resource={tasks} empty={m.today_no_tasks()}>
        {#snippet children()}
          {#if today.length === 0}
            <p class="text-sm text-fg-muted">{m.today_no_tasks()}</p>
          {:else}
            <TaskList tasks={today} {now} />
          {/if}
        {/snippet}
      </ResourceState>
    </Panel>
    <Panel title={m.tasks_section_done_today()}>
      {#if !closed.backendAvailable}
        <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
      {:else if closed.error}
        <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
          {m.error_generic({ message: closed.error })}
        </p>
      {:else if closed.data === null}
        <p class="text-sm text-fg-muted">{m.loading()}</p>
      {:else if doneToday.length === 0}
        <p class="text-sm text-fg-muted">{m.today_no_done()}</p>
      {:else}
        <TaskList tasks={doneToday} {now} />
      {/if}
      <p class="mt-3 text-xs text-fg-muted">
        <button
          type="button"
          class="text-accent underline-offset-2 hover:underline"
          onclick={() => shell.navigate("archive")}
        >
          {m.today_open_archive()}
        </button>
        ·
        <button
          type="button"
          class="text-accent underline-offset-2 hover:underline"
          onclick={() => shell.openTasks("done")}
        >
          {m.today_open_tasks_done_filter()}
        </button>
      </p>
    </Panel>
  </div>
  <Panel title={m.today_events()}>
    <ResourceState resource={events} empty={m.today_no_events()}>
      {#snippet children(items)}
        <ul>
          {#each items as event (event.id)}<EventRow {event} />{/each}
        </ul>
      {/snippet}
    </ResourceState>
  </Panel>
</div>
