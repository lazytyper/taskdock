<script lang="ts">
  import type { NoteSummary } from "../../bindings";
  import { formatDate } from "../../i18n/index.svelte";

  let { note }: { note: NoteSummary } = $props();
</script>

<li class="border-b border-border py-2 last:border-b-0">
  <div class="flex items-baseline justify-between gap-3">
    <p class="truncate font-medium">{note.title}</p>
    <time class="shrink-0 text-xs text-fg-muted" datetime={note.updated_at}>
      {formatDate(note.updated_at, { dateStyle: "medium" })}
    </time>
  </div>
  {#if note.preview}
    <p class="line-clamp-2 text-xs text-fg-muted">{note.preview}</p>
  {/if}
</li>
