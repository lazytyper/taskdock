<script lang="ts">
  import type { EventSummary } from "../../bindings";
  import { formatDate, formatTime, m } from "../../i18n/index.svelte";
  import { calendar, type AnchorRect } from "../../stores/calendar.svelte";
  import { segmentsForDay } from "../../utils/calendar-layout";
  import { toLocalDateString } from "../../utils/dates";
  import { eventColorStyle } from "./labels";

  let { days, events }: { days: Date[]; events: EventSummary[] } = $props();

  let renaming = $state<string | null>(null);
  let draft = $state("");

  const todayKey = toLocalDateString(new Date());
  const groups = $derived(
    days
      .map((day) => {
        const content = segmentsForDay(events, day);
        const items = [...content.allDay.map((event) => ({ event, segment: null })), ...content.timed.map((s) => ({ event: s.event, segment: s }))];
        return { day, key: toLocalDateString(day), items };
      })
      .filter((g) => g.items.length > 0),
  );

  function rectOf(el: Element): AnchorRect {
    const r = el.getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
  }

  function timeText(event: EventSummary, day: Date): string {
    if (event.is_all_day) return m.cal_all_day();
    const startsToday = toLocalDateString(new Date(event.start_at)) === toLocalDateString(day);
    const endsToday = toLocalDateString(new Date(event.end_at)) === toLocalDateString(day);
    return `${startsToday ? formatTime(event.start_at) : "…"}–${endsToday ? formatTime(event.end_at) : "…"}`;
  }

  function startRename(event: EventSummary) {
    renaming = event.id;
    draft = event.title;
  }

  function commitRename(event: EventSummary) {
    if (renaming !== event.id) return;
    renaming = null;
    void calendar.rename(event, draft);
  }

  function focusInput(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<div class="min-h-0 flex-1 overflow-y-auto rounded-xl border border-border bg-surface shadow-elevated" role="list" aria-label={m.cal_grid_label()}>
  {#each groups as group (group.key)}
    <section class="border-b border-border last:border-b-0" role="listitem">
      <h3 class="sticky top-0 z-10 bg-surface-muted px-4 py-1.5 text-xs font-semibold {group.key === todayKey ? 'text-accent' : 'text-fg-muted'}">
        {formatDate(group.day, { weekday: "long", day: "numeric", month: "long" })}
      </h3>
      <ul>
        {#each group.items as { event } (event.id + group.key)}
          <li class="flex items-center gap-3 px-4 py-2 hover:bg-surface-muted/60 {calendar.highlightId === event.id ? 'bg-accent-soft' : ''}" data-event-id={event.id} style={eventColorStyle(event.color)}>
            <span class="h-8 w-1 shrink-0 rounded-full bg-[var(--ev)]"></span>
            <span class="w-28 shrink-0 text-xs text-fg-muted tabular-nums">{timeText(event, group.day)}</span>
            <div class="min-w-0 flex-1">
              {#if renaming === event.id}
                <input
                  use:focusInput
                  class="w-full rounded border border-accent bg-surface px-1.5 py-0.5 text-sm"
                  aria-label={m.cal_title_placeholder()}
                  bind:value={draft}
                  onblur={() => commitRename(event)}
                  onkeydown={(e) => {
                    if (e.key === "Enter") commitRename(event);
                    else if (e.key === "Escape") renaming = null;
                  }}
                />
              {:else}
                <button
                  type="button"
                  class="block w-full truncate text-left text-sm {event.status === 'tentative' ? 'italic' : ''}"
                  ondblclick={() => {
                    calendar.closeEditor();
                    startRename(event);
                  }}
                  onclick={(e) => e.detail < 2 && calendar.openEdit(event, rectOf(e.currentTarget))}
                  onkeydown={(e) => e.key === "F2" && startRename(event)}
                >
                  {event.title || m.cal_untitled()}
                </button>
                {#if event.location}
                  <p class="truncate text-xs text-fg-muted">{event.location}</p>
                {/if}
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p class="p-6 text-sm text-fg-muted">{m.cal_empty_list()}</p>
  {/each}
</div>
