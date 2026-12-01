<script lang="ts">
  import { commands } from "../bindings";
  import NoteRow from "../components/notes/NoteRow.svelte";
  import TaskList from "../components/tasks/TaskList.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";

  const tasks = new Resource(
    () =>
      call(() =>
        commands.listTasks({ scope: "closed", scheduled_until: null, due_before: null, limit: 200, sort: null, category_id: null, tag: null }),
      ),
    ["task"],
  );
  const notes = new Resource(() => call(() => commands.listNotes({ archived: true, limit: 200 })), ["note"]);
  $effect(() => tasks.start());
  $effect(() => notes.start());
</script>

<ViewHeader title={m.archive_heading()} />

<div class="grid gap-4 lg:grid-cols-2">
  <Panel title={m.archive_done_tasks()}>
    <ResourceState resource={tasks} empty={m.archive_restore_empty()}>
      {#snippet children(items)}
        <TaskList tasks={items} />
      {/snippet}
    </ResourceState>
  </Panel>
  <Panel title={m.archive_notes()}>
    <ResourceState resource={notes} empty={m.archive_empty()}>
      {#snippet children(items)}
        <ul>
          {#each items as note (note.id)}<NoteRow {note} />{/each}
        </ul>
      {/snippet}
    </ResourceState>
  </Panel>
</div>
