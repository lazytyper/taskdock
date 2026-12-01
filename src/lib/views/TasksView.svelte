<script lang="ts">
  import { commands } from "../bindings";
  import TaskRow from "../components/tasks/TaskRow.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";

  const tasks = new Resource(
    () => call(() => commands.listTasks({ scope: "open", scheduled_until: null, due_before: null, limit: null })),
    ["task"],
  );
  $effect(() => tasks.start());
</script>

<ViewHeader title={m.tasks_heading()} />

<Panel>
  <ResourceState resource={tasks} empty={m.tasks_empty()}>
    {#snippet children(items)}
      <ul>
        {#each items as task (task.id)}<TaskRow {task} />{/each}
      </ul>
    {/snippet}
  </ResourceState>
</Panel>
