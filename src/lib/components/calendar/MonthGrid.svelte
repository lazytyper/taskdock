<script lang="ts">
  import type { EventSummary } from "../../bindings";
  import { formatDate, formatTime, m } from "../../i18n/index.svelte";
  import { calendar, type AnchorRect } from "../../stores/calendar.svelte";
  import { moveRange, rangeFromMinutes, segmentsForDay } from "../../utils/calendar-layout";
  import { startOfLocalDay, toLocalDateString } from "../../utils/dates";
  import { EVENT_SURFACE, eventColorStyle } from "./labels";

  let { days, events }: { days: Date[]; events: EventSummary[] } = $props();

  const MAX_CHIPS = 3;
  const DRAG_THRESHOLD = 4;
  const DAY_MS = 86_400_000;

  let drag = $state<{ event: EventSummary; from: Date; startX: number; startY: number; dx: number; dy: number; moved: boolean; dropKey: string | null } | null>(null);

  const monthOfAnchor = $derived(calendar.anchor.getMonth());
  const todayKey = toLocalDateString(new Date());
  const weekdays = $derived(days.slice(0, 7).map((d) => formatDate(d, { weekday: "short" })));
  const cells = $derived(
    days.map((day) => {
      const content = segmentsForDay(events, day);
      const items = [...content.allDay, ...content.timed.map((s) => s.event)];
      return { day, key: toLocalDateString(day), items };
    }),
  );

  function rectOf(el: Element): AnchorRect {
    const r = el.getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
  }

  function createOn(e: MouseEvent, day: Date) {
    if (e.target !== e.currentTarget) return;
    calendar.openCreate(rangeFromMinutes(day, 9 * 60, 10 * 60), false, rectOf(e.currentTarget as Element));
  }

  function begin(e: PointerEvent, event: EventSummary, from: Date) {
    if (e.button !== 0) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { event, from, startX: e.clientX, startY: e.clientY, dx: 0, dy: 0, moved: false, dropKey: null };
  }

  function cellUnder(x: number, y: number): string | null {
    const cell = document.elementsFromPoint(x, y).find((el): el is HTMLElement => el instanceof HTMLElement && el.dataset.day !== undefined);
    return cell?.dataset.day ?? null;
  }

  function track(e: PointerEvent) {
    if (!drag) return;
    drag.dx = e.clientX - drag.startX;
    drag.dy = e.clientY - drag.startY;
    if (!drag.moved && Math.hypot(drag.dx, drag.dy) >= DRAG_THRESHOLD) drag.moved = true;
    if (drag.moved) drag.dropKey = cellUnder(e.clientX, e.clientY);
  }

  function finish(e: PointerEvent, cancelled = false) {
    const current = drag;
    drag = null;
    if (!current || cancelled) return;
    if (!current.moved) {
      calendar.openEdit(current.event, rectOf(e.currentTarget as Element));
      return;
    }
    const target = cellUnder(e.clientX, e.clientY);
    if (!target) return;
    const [y, mo, d] = target.split("-").map(Number);
    const delta = Math.round((new Date(y!, mo! - 1, d!).getTime() - startOfLocalDay(current.from).getTime()) / DAY_MS);
    if (delta !== 0) void calendar.applyRange(current.event, moveRange(current.event, delta, 0));
  }

  function key(e: KeyboardEvent, event: EventSummary, day: Date) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      calendar.openEdit(event, rectOf(e.currentTarget as Element));
    } else if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      void calendar.applyRange(event, moveRange(event, e.key === "ArrowLeft" ? -1 : 1, 0));
    } else if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      void calendar.applyRange(event, moveRange(event, e.key === "ArrowUp" ? -7 : 7, 0));
    }
    void day;
  }

  function chipLabel(event: EventSummary): string {
    const title = event.title || m.cal_untitled();
    return event.is_all_day ? title : `${formatTime(event.start_at)} ${title}`;
  }
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-elevated" role="grid" aria-label={m.cal_grid_label()}>
  <div class="grid grid-cols-7 border-b border-border bg-surface-muted text-xs text-fg-muted">
    {#each weekdays as wd, i (i)}
      <div class="px-2 py-1.5">{wd}</div>
    {/each}
  </div>
  <div class="grid min-h-0 flex-1 grid-cols-7 overflow-y-auto" style="grid-template-rows: repeat({Math.ceil(days.length / 7)}, minmax(5.5rem, 1fr))">
    {#each cells as cell (cell.key)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        data-day={cell.key}
        class="flex min-w-0 flex-col gap-0.5 border-r border-b border-border p-1 text-xs [&:nth-child(7n)]:border-r-0 {cell.day.getMonth() === monthOfAnchor ? '' : 'bg-surface-muted/50 text-fg-muted'} {drag?.dropKey === cell.key ? 'bg-accent-soft' : ''}"
        onclick={(e) => createOn(e, cell.day)}
      >
        <button
          type="button"
          class="inline-flex size-6 shrink-0 items-center justify-center self-start rounded-full hover:bg-surface-muted {cell.key === todayKey ? 'bg-accent font-semibold text-accent-contrast hover:bg-accent' : ''}"
          aria-label={formatDate(cell.day, { dateStyle: "full" })}
          onclick={() => calendar.goToDay(cell.day, "day")}
        >
          {cell.day.getDate()}
        </button>
        {#each cell.items.slice(0, MAX_CHIPS) as event (event.id)}
          {@const moving = drag?.moved && drag.event.id === event.id && drag.from.getTime() === cell.day.getTime()}
          <div
            role="button"
            tabindex="0"
            data-event-id={event.id}
            aria-label={chipLabel(event)}
            class="cursor-grab touch-none truncate rounded px-1.5 py-0.5 select-none {EVENT_SURFACE} {calendar.highlightId === event.id ? 'ring-2 ring-accent' : ''}"
            style="{eventColorStyle(event.color)};{moving ? `transform:translate(${drag?.dx}px,${drag?.dy}px);z-index:30;opacity:.85;position:relative;` : ''}"
            onpointerdown={(e) => begin(e, event, cell.day)}
            onpointermove={track}
            onpointerup={finish}
            onpointercancel={(e) => finish(e, true)}
            onkeydown={(e) => key(e, event, cell.day)}
          >
            {chipLabel(event)}
          </div>
        {/each}
        {#if cell.items.length > MAX_CHIPS}
          <button type="button" class="self-start rounded px-1 text-fg-muted hover:text-fg" onclick={() => calendar.goToDay(cell.day, "day")}>
            {m.cal_more({ count: cell.items.length - MAX_CHIPS })}
          </button>
        {/if}
      </div>
    {/each}
  </div>
</div>
