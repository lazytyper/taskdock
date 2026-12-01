<script lang="ts">
  import Bell from "@lucide/svelte/icons/bell";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { reminders } from "../../stores/reminders.svelte";

  $effect(() => reminders.start());

  function whenText(type: string, at: string | null | undefined, fallback: string): string {
    const when = formatDate(at ?? fallback, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
    return type === "event" ? m.rem_starts({ time: when }) : m.rem_due({ time: when });
  }
</script>

{#if reminders.items.length > 0}
  <section aria-label={m.rem_region()} class="fixed right-4 bottom-4 z-[60] flex w-80 flex-col gap-2">
    {#each reminders.items as { reminder, missed } (reminder.id)}
      <div class="rounded-xl border border-border bg-surface p-3 shadow-elevated" role="alert">
        <div class="flex items-start gap-2">
          <Bell size={16} class="mt-0.5 shrink-0 text-accent" />
          <div class="min-w-0 flex-1">
            <p class="truncate text-sm font-medium">{reminder.title}</p>
            <p class="text-xs text-fg-muted">
              {#if missed}<span class="mr-1 rounded bg-danger-soft px-1 text-danger">{m.rem_missed()}</span>{/if}
              {whenText(reminder.item_type, reminder.item_at, reminder.trigger_at)}
            </p>
          </div>
        </div>
        <div class="mt-2 flex flex-wrap items-center gap-1.5 text-xs">
          <button type="button" class="rounded-md bg-accent px-2 py-1 text-accent-contrast hover:opacity-90" onclick={() => reminders.open(reminder)}>{m.rem_open()}</button>
          <span class="ml-1 text-fg-muted">{m.rem_snooze_label()}</span>
          <button type="button" class="rounded-md border border-border px-2 py-1 hover:bg-surface-muted" onclick={() => reminders.snooze(reminder, 10)}>{m.rem_snooze_10()}</button>
          <button type="button" class="rounded-md border border-border px-2 py-1 hover:bg-surface-muted" onclick={() => reminders.snooze(reminder, 60)}>{m.rem_snooze_60()}</button>
          <button type="button" class="ml-auto rounded-md px-2 py-1 text-fg-muted hover:bg-surface-muted" onclick={() => reminders.dismiss(reminder)}>{m.rem_dismiss()}</button>
        </div>
      </div>
    {/each}
    {#if reminders.items.length > 1}
      <button type="button" class="self-end rounded-md bg-surface px-2 py-1 text-xs text-fg-muted shadow-elevated hover:text-fg" onclick={() => reminders.dismissAll()}>
        {m.rem_dismiss_all()}
      </button>
    {/if}
  </section>
{/if}
