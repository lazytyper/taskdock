<script lang="ts">
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import X from "@lucide/svelte/icons/x";
  import { m } from "../../i18n/index.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";

  const toast = $derived(tasksStore.toast);
</script>

{#if toast}
  <div
    role={toast.kind === "error" ? "alert" : "status"}
    class="fixed right-6 bottom-6 z-50 flex max-w-md items-center gap-3 rounded-xl border px-4 py-2.5 text-sm shadow-elevated
      {toast.kind === 'error' ? 'border-danger bg-danger-soft text-danger' : 'border-border bg-surface text-fg'}"
  >
    <span class="min-w-0 flex-1">{toast.text}</span>
    {#if toast.undoable && tasksStore.undoState.can_undo}
      <button
        type="button"
        onclick={() => tasksStore.undo()}
        class="inline-flex items-center gap-1 rounded-md px-2 py-1 font-medium text-accent hover:bg-accent-soft"
      >
        <Undo2 size={14} />
        {m.tasks_toast_undo()}
      </button>
    {/if}
    <button
      type="button"
      onclick={() => tasksStore.dismissToast()}
      class="rounded p-1 text-fg-muted hover:bg-surface-muted"
      aria-label={m.tasks_toast_dismiss()}
    >
      <X size={14} />
    </button>
  </div>
{/if}
