<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import { m } from "../../i18n/index.svelte";
  import type { SaveState } from "../../utils/autosave";

  let { state, error, onretry }: { state: SaveState; error: string | null; onretry: () => void } = $props();
</script>

<span class="inline-flex items-center gap-1 text-xs text-fg-muted" role="status" aria-live="polite">
  {#if state === "pending"}
    <span class="size-1.5 rounded-full bg-amber-500" aria-hidden="true"></span>{m.notes_save_pending()}
  {:else if state === "saving"}
    <LoaderCircle size={12} class="animate-spin" />{m.notes_save_saving()}
  {:else if state === "saved"}
    <Check size={12} />{m.notes_save_saved()}
  {:else if state === "error"}
    <CircleAlert size={12} class="text-danger" />
    <span class="text-danger" title={error ?? undefined}>{m.notes_save_error()}</span>
    <button type="button" class="underline hover:text-fg" onclick={onretry}>{m.notes_save_retry()}</button>
  {/if}
</span>
