<script lang="ts">
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Download from "@lucide/svelte/icons/download";
  import Plus from "@lucide/svelte/icons/plus";
  import Upload from "@lucide/svelte/icons/upload";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { calendar } from "../../stores/calendar.svelte";
  import { CALENDAR_MODES, isoWeek, type CalendarMode } from "../../utils/calendar-range";
  import { rangeFromMinutes } from "../../utils/calendar-layout";

  const modeLabels: Record<CalendarMode, () => string> = {
    day: m.cal_mode_day,
    week: m.cal_mode_week,
    month: m.cal_mode_month,
    list: m.cal_mode_list,
  };

  const title = $derived.by(() => {
    const { start, end, days } = calendar.range;
    switch (calendar.mode) {
      case "day":
        return formatDate(start, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
      case "week":
        return `${formatDate(start, { day: "numeric", month: "short" })} – ${formatDate(days[6]!, { day: "numeric", month: "short", year: "numeric" })} · ${m.cal_week_number({ week: isoWeek(days[3]!) })}`;
      case "month":
        return formatDate(calendar.anchor, { month: "long", year: "numeric" });
      case "list":
        return `${formatDate(start, { day: "numeric", month: "short" })} – ${formatDate(new Date(end.getTime() - 1), { day: "numeric", month: "short", year: "numeric" })}`;
    }
  });

  function newEvent(e: MouseEvent) {
    const base = new Date();
    const day = calendar.mode === "day" || calendar.mode === "list" ? calendar.anchor : base;
    const startMin = Math.min(23 * 60, (base.getHours() + 1) * 60);
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    calendar.openCreate(rangeFromMinutes(day, startMin, startMin + 60), false, { left: r.left, right: r.right, top: r.bottom + 4, bottom: r.bottom + 4 });
  }

  const button = "rounded-md border border-border p-1.5 hover:bg-surface-muted";
</script>

<div class="mb-3 flex flex-wrap items-center gap-2">
  <div class="flex items-center gap-1">
    <button type="button" class={button} aria-label={m.cal_prev()} onclick={() => calendar.shift(-1)}><ChevronLeft size={16} /></button>
    <button type="button" class="rounded-md border border-border px-2.5 py-1 text-sm hover:bg-surface-muted" onclick={() => calendar.goToday()}>
      {m.calendar_today()}
    </button>
    <button type="button" class={button} aria-label={m.cal_next()} onclick={() => calendar.shift(1)}><ChevronRight size={16} /></button>
  </div>
  <h2 class="min-w-0 flex-1 truncate text-base font-semibold" aria-live="polite">{title}</h2>

  <div class="flex overflow-hidden rounded-md border border-border text-sm" role="group" aria-label={m.cal_mode_label()}>
    {#each CALENDAR_MODES as mode (mode)}
      <button
        type="button"
        aria-pressed={calendar.mode === mode}
        class="px-2.5 py-1 {calendar.mode === mode ? 'bg-accent text-accent-contrast' : 'hover:bg-surface-muted'}"
        onclick={() => calendar.setMode(mode)}
      >
        {modeLabels[mode]()}
      </button>
    {/each}
  </div>

  <button type="button" data-new-event class="{button} inline-flex items-center gap-1 px-2.5 text-sm" onclick={newEvent}>
    <Plus size={14} />
    {m.cal_new_event()}
  </button>
  {#if calendar.backendAvailable}
    <button type="button" class={button} title={m.cal_import()} aria-label={m.cal_import()} onclick={() => calendar.importIcs()}><Upload size={16} /></button>
    <button type="button" class={button} title={m.cal_export()} aria-label={m.cal_export()} onclick={() => calendar.exportIcs()}><Download size={16} /></button>
  {/if}
</div>

{#if calendar.notice}
  <div class="mb-3 flex items-start justify-between gap-3 rounded-lg bg-accent-soft px-3 py-2 text-sm" role="status">
    <div>
      <p>{calendar.notice.text}</p>
      {#if calendar.notice.detail.length > 0}
        <details class="mt-1 text-xs text-fg-muted">
          <summary>{m.cal_import_warnings({ count: calendar.notice.detail.length })}</summary>
          <ul class="mt-1 list-disc pl-4">
            {#each calendar.notice.detail as line, i (i)}<li>{line}</li>{/each}
          </ul>
        </details>
      {/if}
    </div>
    <button type="button" class="text-xs text-fg-muted hover:text-fg" onclick={() => (calendar.notice = null)}>{m.cal_close()}</button>
  </div>
{/if}
