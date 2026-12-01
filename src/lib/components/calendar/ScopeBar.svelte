<script lang="ts">
  import { m } from "../../i18n/index.svelte";
  import { calendar } from "../../stores/calendar.svelte";

  const pending = $derived(calendar.pendingScope);
</script>

<svelte:window onkeydown={(e) => pending && e.key === "Escape" && void calendar.resolveScope(null)} />

{#if pending}
  <div
    role="alertdialog"
    aria-label={m.cal_scope_edit()}
    class="fixed bottom-6 left-1/2 z-50 flex w-max max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-wrap items-center gap-2 rounded-xl border border-border bg-surface px-4 py-3 shadow-elevated"
  >
    <p class="text-sm">
      <span class="font-medium">{m.cal_scope_edit()}</span>
      <span class="text-fg-muted">{pending.event.title || m.cal_untitled()}</span>
    </p>
    {#if pending.allowThis}
      <button type="button" class="rounded-md border border-border px-2.5 py-1 text-sm hover:bg-surface-muted" onclick={() => calendar.resolveScope("this")}>
        {m.cal_scope_this()}
      </button>
    {/if}
    <button type="button" class="rounded-md bg-accent px-2.5 py-1 text-sm text-accent-contrast hover:opacity-90" onclick={() => calendar.resolveScope("all")}>
      {m.cal_scope_all()}
    </button>
    <button type="button" class="rounded-md px-2.5 py-1 text-sm text-fg-muted hover:bg-surface-muted" onclick={() => calendar.resolveScope(null)}>
      {m.cal_cancel()}
    </button>
  </div>
{/if}
