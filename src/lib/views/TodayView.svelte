<script lang="ts">
  import { commands } from "../bindings";
  import EventRow from "../components/calendar/EventRow.svelte";
  import TaskRow from "../components/tasks/TaskRow.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { formatDate, m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";
  import { addDays, startOfLocalDay, toLocalDateString, toUtcIso } from "../utils/dates";

  const now = new Date();
  const dayStart = startOfLocalDay(now);
  const dayEnd = addDays(dayStart, 1);

  const tasks = new Resource(
    () =>
      call(() =>
        commands.listTasks({
          scope: "open",
          scheduled_until: toLocalDateString(now),
          due_before: toUtcIso(dayEnd),
          limit: null,
        }),
      ),
    ["task"],
  );
  const events = new Resource(
    () => call(() => commands.listEventsInRange(toUtcIso(dayStart), toUtcIso(dayEnd))),
    ["event"],
  );

  $effect(() => tasks.start());
  $effect(() => events.start());
</script>

<ViewHeader title={m.today_heading()} subtitle={formatDate(now, { dateStyle: "full" })} />

<div class="grid gap-4 lg:grid-cols-2">
  <Panel title={m.today_open_tasks()}>
    <ResourceState resource={tasks} empty={m.today_no_tasks()}>
      {#snippet children(items)}
        <ul>
          {#each items as task (task.id)}<TaskRow {task} />{/each}
        </ul>
      {/snippet}
    </ResourceState>
  </Panel>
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
