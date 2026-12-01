<script lang="ts">
  import type { EventSummary } from "../../bindings";
  import { formatDate, formatTime } from "../../i18n/index.svelte";

  let { event, showDate = false }: { event: EventSummary; showDate?: boolean } = $props();
</script>

<li class="flex items-start gap-3 border-b border-border py-2 last:border-b-0">
  <div class="w-28 shrink-0 text-xs text-fg-muted tabular-nums">
    {#if showDate}
      <div>{formatDate(event.start_at, { weekday: "short", day: "numeric", month: "short" })}</div>
    {/if}
    {#if !event.is_all_day}
      <div>{formatTime(event.start_at)}–{formatTime(event.end_at)}</div>
    {/if}
  </div>
  <div class="min-w-0 flex-1">
    <p class="truncate {event.status === 'tentative' ? 'italic' : ''}">{event.title}</p>
    {#if event.location}
      <p class="truncate text-xs text-fg-muted">{event.location}</p>
    {/if}
  </div>
</li>
