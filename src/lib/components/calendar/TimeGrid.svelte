<script lang="ts">
  import { tick } from "svelte";
  import type { EventSummary } from "../../bindings";
  import { formatDate, formatTime, m } from "../../i18n/index.svelte";
  import { calendar, type AnchorRect } from "../../stores/calendar.svelte";
  import {
    MINUTES_PER_DAY,
    SNAP_MINUTES,
    allDayRange,
    clamp,
    layoutOverlaps,
    moveRange,
    rangeFromMinutes,
    resizeRange,
    segmentsForDay,
    snap,
    type PositionedSegment,
  } from "../../utils/calendar-layout";
  import { toLocalDateString } from "../../utils/dates";
  import { EVENT_SURFACE, eventColorStyle } from "./labels";

  let { days, events }: { days: Date[]; events: EventSummary[] } = $props();

  const HOUR_PX = 48;
  const DRAG_THRESHOLD = 4;
  const GRID_HEIGHT = 24 * HOUR_PX;
  const hours = Array.from({ length: 24 }, (_, h) => h);

  let scroller = $state<HTMLDivElement>();
  let now = $state(new Date());
  let drag = $state<{
    kind: "move" | "resize";
    event: EventSummary;
    startX: number;
    startY: number;
    dx: number;
    dy: number;
    moved: boolean;
    colWidth: number;
    index: number;
  } | null>(null);
  let draft = $state<{ index: number; from: number; to: number; moved: boolean } | null>(null);

  const columns = $derived(
    days.map((day) => {
      const content = segmentsForDay(events, day);
      return { day, key: toLocalDateString(day), allDay: content.allDay, timed: layoutOverlaps(content.timed) };
    }),
  );
  const todayKey = $derived(toLocalDateString(now));
  const nowMinutes = $derived(now.getHours() * 60 + now.getMinutes());
  const gridTemplate = $derived(`repeat(${days.length}, minmax(0, 1fr))`);
  const compact = $derived(days.length === 1);

  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 60_000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    void calendar.mode;
    void tick().then(() => {
      if (!scroller) return;
      const firstTimed = Math.min(...columns.flatMap((c) => c.timed.map((s) => s.startMin)), 8 * 60);
      const target = days.some((d) => toLocalDateString(d) === todayKey) ? Math.min(now.getHours() * 60 - 90, firstTimed) : firstTimed - 60;
      scroller.scrollTop = Math.max(0, (target / 60) * HOUR_PX);
    });
  });

  function rectOf(el: Element): AnchorRect {
    const r = el.getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
  }

  function minutesAt(col: HTMLElement, clientY: number): number {
    return clamp(((clientY - col.getBoundingClientRect().top) / HOUR_PX) * 60, 0, MINUTES_PER_DAY);
  }

  function timeLabel(event: EventSummary): string {
    return `${formatTime(event.start_at)}–${formatTime(event.end_at)}`;
  }

  function columnStyle(seg: PositionedSegment): string {
    const top = (seg.startMin / 60) * HOUR_PX;
    const height = Math.max(((seg.endMin - seg.startMin) / 60) * HOUR_PX - 2, 14);
    const width = 100 / seg.columns;
    return `top:${top}px;height:${height}px;left:calc(${seg.column * width}% + 1px);width:calc(${width}% - 3px);${eventColorStyle(seg.event.color)}`;
  }

  function dragStyle(event: EventSummary): string {
    if (!drag?.moved || drag.event.id !== event.id) return "";
    if (drag.kind === "move") {
      const { dayDelta, minuteDelta } = moveDeltas();
      return `transform:translate(${dayDelta * drag.colWidth}px,${(minuteDelta / 60) * HOUR_PX}px);z-index:30;opacity:.85;`;
    }
    return "z-index:30;";
  }

  function resizeDelta(): number {
    return drag ? snap((drag.dy / HOUR_PX) * 60) : 0;
  }

  function moveDeltas(): { dayDelta: number; minuteDelta: number } {
    if (!drag) return { dayDelta: 0, minuteDelta: 0 };
    const dayDelta = clamp(Math.round(drag.dx / drag.colWidth), -drag.index, days.length - 1 - drag.index);
    return { dayDelta, minuteDelta: snap((drag.dy / HOUR_PX) * 60) };
  }

  function beginDrag(e: PointerEvent, event: EventSummary, kind: "move" | "resize", index: number, colWidth: number) {
    if (e.button !== 0) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { kind, event, startX: e.clientX, startY: e.clientY, dx: 0, dy: 0, moved: false, colWidth, index };
  }

  function moveDrag(e: PointerEvent) {
    if (!drag) return;
    drag.dx = e.clientX - drag.startX;
    drag.dy = e.clientY - drag.startY;
    if (!drag.moved && Math.hypot(drag.dx, drag.dy) >= DRAG_THRESHOLD) drag.moved = true;
  }

  function endDrag(e: PointerEvent, target: HTMLElement, cancelled = false) {
    const current = drag;
    drag = null;
    if (!current) return;
    if (!current.moved) {
      if (!cancelled && current.kind === "move") calendar.openEdit(current.event, rectOf(target));
      return;
    }
    if (cancelled) return;
    if (current.kind === "resize") {
      const delta = snap((current.dy / HOUR_PX) * 60);
      if (delta !== 0) void calendar.applyRange(current.event, resizeRange(current.event, delta));
      return;
    }
    const dayDelta = clamp(Math.round(current.dx / current.colWidth), -current.index, days.length - 1 - current.index);
    const minuteDelta = snap((current.dy / HOUR_PX) * 60);
    if (dayDelta !== 0 || minuteDelta !== 0) void calendar.applyRange(current.event, moveRange(current.event, dayDelta, minuteDelta));
  }

  function beginCreate(e: PointerEvent, index: number) {
    if (e.button !== 0 || e.target !== e.currentTarget) return;
    const col = e.currentTarget as HTMLElement;
    col.setPointerCapture(e.pointerId);
    const minute = snap(minutesAt(col, e.clientY));
    draft = { index, from: minute, to: minute, moved: false };
  }

  function moveCreate(e: PointerEvent) {
    if (!draft) return;
    const col = e.currentTarget as HTMLElement;
    draft.to = snap(minutesAt(col, e.clientY));
    if (Math.abs(draft.to - draft.from) >= SNAP_MINUTES) draft.moved = true;
  }

  function endCreate(e: PointerEvent, cancelled = false) {
    const current = draft;
    draft = null;
    if (!current || cancelled) return;
    const col = e.currentTarget as HTMLElement;
    const day = days[current.index]!;
    const range = current.moved ? rangeFromMinutes(day, current.from, current.to) : rangeFromMinutes(day, current.from, current.from + 60);
    const r = col.getBoundingClientRect();
    const top = r.top + (Math.min(current.from, current.to) / 60) * HOUR_PX;
    calendar.openCreate(range, false, { left: r.left, right: r.right, top, bottom: top + HOUR_PX });
  }

  function createAllDay(e: MouseEvent, day: Date) {
    if (e.target !== e.currentTarget) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    calendar.openCreate(allDayRange(day), true, { left: r.left, right: r.right, top: r.top, bottom: r.bottom });
  }

  let allDayDrag = $state<{ event: EventSummary; startX: number; dx: number; moved: boolean; colWidth: number; index: number } | null>(null);

  function beginAllDayDrag(e: PointerEvent, event: EventSummary, index: number, colWidth: number) {
    if (e.button !== 0) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    allDayDrag = { event, startX: e.clientX, dx: 0, moved: false, colWidth, index };
  }

  function moveAllDayDrag(e: PointerEvent) {
    if (!allDayDrag) return;
    allDayDrag.dx = e.clientX - allDayDrag.startX;
    if (Math.abs(allDayDrag.dx) >= DRAG_THRESHOLD) allDayDrag.moved = true;
  }

  function endAllDayDrag(e: PointerEvent, target: HTMLElement, cancelled = false) {
    const current = allDayDrag;
    allDayDrag = null;
    if (!current || cancelled) return;
    if (!current.moved) {
      calendar.openEdit(current.event, rectOf(target));
      return;
    }
    const dayDelta = clamp(Math.round(current.dx / current.colWidth), -current.index, days.length - 1 - current.index);
    if (dayDelta !== 0) void calendar.applyRange(current.event, moveRange(current.event, dayDelta, 0));
  }

  function nudge(e: KeyboardEvent, event: EventSummary) {
    const target = e.currentTarget as HTMLElement;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      calendar.openEdit(event, rectOf(target));
      return;
    }
    if (!e.altKey) return;
    const step: Record<string, [number, number]> = {
      ArrowUp: [0, -SNAP_MINUTES],
      ArrowDown: [0, SNAP_MINUTES],
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
    };
    const delta = step[e.key];
    if (!delta) return;
    e.preventDefault();
    if (e.shiftKey && delta[0] === 0 && !event.is_all_day) void calendar.applyRange(event, resizeRange(event, delta[1]));
    else void calendar.applyRange(event, moveRange(event, delta[0], event.is_all_day ? 0 : delta[1]));
  }

  function eventAria(event: EventSummary): string {
    return m.cal_event_label({ title: event.title || m.cal_untitled(), time: event.is_all_day ? m.cal_all_day() : timeLabel(event) });
  }
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-elevated" role="grid" aria-label={m.cal_grid_label()}>
  <div bind:this={scroller} class="min-h-0 flex-1 overflow-y-auto">
  <div class="sticky top-0 z-20 bg-surface">
  <div class="flex border-b border-border bg-surface-muted">
    <div class="w-14 shrink-0"></div>
    <div class="grid min-w-0 flex-1" style="grid-template-columns: {gridTemplate}">
      {#each columns as col (col.key)}
        <button
          type="button"
          class="border-l border-border px-2 py-1.5 text-left text-xs hover:bg-surface"
          onclick={() => calendar.goToDay(col.day, "day")}
        >
          <span class="text-fg-muted">{formatDate(col.day, { weekday: compact ? "long" : "short" })}</span>
          <span
            class="ml-1 inline-flex size-6 items-center justify-center rounded-full text-sm {col.key === todayKey ? 'bg-accent font-semibold text-accent-contrast' : ''}"
          >
            {col.day.getDate()}
          </span>
        </button>
      {/each}
    </div>
  </div>

  <div class="flex border-b border-border">
    <div class="flex w-14 shrink-0 items-start justify-end pt-1.5 pr-2 text-[10px] text-fg-muted">{m.cal_all_day()}</div>
    <div class="grid min-w-0 flex-1" style="grid-template-columns: {gridTemplate}">
      {#each columns as col, index (col.key)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="flex min-h-8 flex-col gap-0.5 border-l border-border p-0.5"
          onclick={(e) => createAllDay(e, col.day)}
        >
          {#each col.allDay as event (event.id)}
              {@const moving = allDayDrag?.moved && allDayDrag.event.id === event.id}
              <div
                role="button"
                tabindex="0"
                aria-label={eventAria(event)}
                data-event-id={event.id}
                class="cursor-grab touch-none truncate rounded px-1.5 py-0.5 text-xs select-none {EVENT_SURFACE} {calendar.highlightId === event.id ? 'ring-2 ring-accent' : ''}"
                style="{eventColorStyle(event.color)};{moving ? `transform:translateX(${allDayDrag?.dx}px);z-index:30;opacity:.85` : ''}"
                onpointerdown={(e) => beginAllDayDrag(e, event, index, (e.currentTarget as HTMLElement).parentElement!.getBoundingClientRect().width)}
                onpointermove={moveAllDayDrag}
                onpointerup={(e) => endAllDayDrag(e, e.currentTarget as HTMLElement)}
                onpointercancel={(e) => endAllDayDrag(e, e.currentTarget as HTMLElement, true)}
                onkeydown={(e) => nudge(e, event)}
              >
                {event.title || m.cal_untitled()}
              </div>
          {/each}
        </div>
      {/each}
    </div>
  </div>

  </div>

    <div class="flex" style="height: {GRID_HEIGHT}px">
      <div class="relative w-14 shrink-0">
        {#each hours as h (h)}
          {#if h > 0}
            <span class="absolute right-2 -translate-y-1/2 text-[10px] text-fg-muted tabular-nums" style="top: {h * HOUR_PX}px">
              {String(h).padStart(2, "0")}:00
            </span>
          {/if}
        {/each}
      </div>
      <div class="grid min-w-0 flex-1" style="grid-template-columns: {gridTemplate}">
        {#each columns as col, index (col.key)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="relative touch-none border-l border-border"
            data-day={col.key}
            style="background-image: repeating-linear-gradient(to bottom, transparent 0, transparent {HOUR_PX - 1}px, var(--color-border) {HOUR_PX - 1}px, var(--color-border) {HOUR_PX}px)"
            onpointerdown={(e) => beginCreate(e, index)}
            onpointermove={moveCreate}
            onpointerup={endCreate}
            onpointercancel={(e) => endCreate(e, true)}
          >
            {#if draft && draft.index === index && draft.moved}
              <div
                class="pointer-events-none absolute inset-x-0.5 rounded bg-accent-soft ring-1 ring-accent"
                style="top: {(Math.min(draft.from, draft.to) / 60) * HOUR_PX}px; height: {(Math.abs(draft.to - draft.from) / 60) * HOUR_PX}px"
              ></div>
            {/if}

            {#each col.timed as seg (seg.event.id + seg.day)}
              {@const resizing = drag?.kind === "resize" && drag.moved && drag.event.id === seg.event.id}
              <div
                role="button"
                tabindex="0"
                aria-label={eventAria(seg.event)}
                data-event-id={seg.event.id}
                class="group absolute cursor-grab touch-none overflow-hidden rounded px-1.5 py-0.5 text-xs select-none {EVENT_SURFACE} {calendar.highlightId === seg.event.id ? 'ring-2 ring-accent' : ''} {seg.event.status === 'tentative' ? 'opacity-70' : ''}"
                style="{columnStyle(seg)};{dragStyle(seg.event)}{resizing ? `height:${Math.max(((seg.endMin - seg.startMin + resizeDelta()) / 60) * HOUR_PX - 2, 14)}px;` : ''}"
                onpointerdown={(e) => beginDrag(e, seg.event, "move", index, (e.currentTarget as HTMLElement).parentElement!.getBoundingClientRect().width)}
                onpointermove={moveDrag}
                onpointerup={(e) => endDrag(e, e.currentTarget as HTMLElement)}
                onpointercancel={(e) => endDrag(e, e.currentTarget as HTMLElement, true)}
                onkeydown={(e) => nudge(e, seg.event)}
              >
                <p class="truncate font-medium">{seg.event.title || m.cal_untitled()}</p>
                {#if seg.endMin - seg.startMin >= 40}
                  <p class="truncate text-[10px] text-fg-muted tabular-nums">{timeLabel(seg.event)}</p>
                {/if}
                {#if seg.endMin - seg.startMin >= 60 && seg.event.location}
                  <p class="truncate text-[10px] text-fg-muted">{seg.event.location}</p>
                {/if}
                {#if !seg.continuesAfter}
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <div
                    class="absolute inset-x-0 bottom-0 h-1.5 cursor-ns-resize"
                    onpointerdown={(e) => beginDrag(e, seg.event, "resize", index, 1)}
                    onpointermove={moveDrag}
                    onpointerup={(e) => endDrag(e, e.currentTarget as HTMLElement)}
                    onpointercancel={(e) => endDrag(e, e.currentTarget as HTMLElement, true)}
                  ></div>
                {/if}
              </div>
            {/each}

            {#if col.key === todayKey}
              <div class="pointer-events-none absolute inset-x-0 z-10 flex items-center" style="top: {(nowMinutes / 60) * HOUR_PX}px">
                <span class="-ml-1 size-2 rounded-full bg-danger"></span>
                <span class="h-px flex-1 bg-danger"></span>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>
