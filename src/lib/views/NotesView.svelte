<script lang="ts">
  import { commands } from "../bindings";
  import NoteRow from "../components/notes/NoteRow.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ResourceState from "../components/ui/ResourceState.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { Resource } from "../stores/resource.svelte";

  const notes = new Resource(() => call(() => commands.listNotes({ archived: false, limit: null })), ["note"]);
  $effect(() => notes.start());
</script>

<ViewHeader title={m.notes_heading()} />

<Panel>
  <ResourceState resource={notes} empty={m.notes_empty()}>
    {#snippet children(items)}
      <ul>
        {#each items as note (note.id)}<NoteRow {note} />{/each}
      </ul>
    {/snippet}
  </ResourceState>
</Panel>
