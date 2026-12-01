<script lang="ts">
  import type { NoteSummary } from "../../bindings";
  import { formatDate } from "../../i18n/index.svelte";
  import { focus } from "../../stores/focus.svelte";

  let { note }: { note: NoteSummary } = $props();
</script>

<li class="border-b border-border last:border-b-0">
  <button
    type="button"
    class="block w-full py-2 text-left hover:text-accent"
    onclick={() => focus.open({ type: "note", id: note.id, archived: note.is_archived })}
  >
    <span class="flex items-baseline justify-between gap-3">
      <span class="truncate font-medium">{note.title}</span>
      <time class="shrink-0 text-xs text-fg-muted" datetime={note.updated_at}>
        {formatDate(note.updated_at, { dateStyle: "medium" })}
      </time>
    </span>
    {#if note.preview}
      <span class="line-clamp-2 text-xs text-fg-muted">{note.preview}</span>
    {/if}
  </button>
</li>
