<script lang="ts">
  import { commands } from "../bindings";
  import EventRow from "../components/calendar/EventRow.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";
  import { addDays, startOfLocalDay, toUtcIso } from "../utils/dates";

  const start = startOfLocalDay(new Date());
  const end = addDays(start, 30);

  const events = new Resource(
    () => call(() => commands.listEventsInRange(toUtcIso(start), toUtcIso(end))),
    ["event"],
  );
  $effect(() => events.start());
</script>

<ViewHeader title={m.events_heading()} subtitle={m.events_upcoming()} />

<Panel>
  <ResourceState resource={events} empty={m.events_empty()}>
    {#snippet children(items)}
      <ul>
        {#each items as event (event.id)}<EventRow {event} showDate />{/each}
      </ul>
    {/snippet}
  </ResourceState>
</Panel>
