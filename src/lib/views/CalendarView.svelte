<script lang="ts">
  import AgendaList from "../components/calendar/AgendaList.svelte";
  import CalendarToolbar from "../components/calendar/CalendarToolbar.svelte";
  import EventEditor from "../components/calendar/EventEditor.svelte";
  import MonthGrid from "../components/calendar/MonthGrid.svelte";
  import ScopeBar from "../components/calendar/ScopeBar.svelte";
  import TimeGrid from "../components/calendar/TimeGrid.svelte";
  import { m } from "../i18n/index.svelte";
  import { calendar } from "../stores/calendar.svelte";
  import { focus } from "../stores/focus.svelte";
  import type { CalendarMode } from "../utils/calendar-range";

  $effect(() => calendar.start());
  $effect(() => {
    const target = focus.take("event");
    if (target) void calendar.revealEvent(target.id);
  });
  $effect(() => {
    void calendar.rangeKey;
    void calendar.reload();
  });

  const MODE_KEYS: Record<string, CalendarMode> = { d: "day", w: "week", m: "month", l: "list" };

  function isTyping(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    return !!el && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName));
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey || isTyping(e.target) || calendar.editor) return;
    const key = e.key.toLowerCase();
    const mode = MODE_KEYS[key];
    if (mode) calendar.setMode(mode);
    else if (key === "t") calendar.goToday();
    else if (key === "arrowleft") calendar.shift(-1);
    else if (key === "arrowright") calendar.shift(1);
    else if (key === "n") document.querySelector<HTMLButtonElement>("[data-new-event]")?.click();
    else return;
    e.preventDefault();
  }

  const days = $derived(calendar.range.days);
</script>

<svelte:window onkeydown={onKeydown} />

<div class="flex h-full min-h-[34rem] flex-col">
  <CalendarToolbar />

  {#if calendar.error}
    <p class="mb-3 rounded-lg bg-danger-soft px-3 py-2 text-sm text-danger" role="alert">{m.cal_error_load({ message: calendar.error })}</p>
  {/if}

  {#if calendar.mode === "day" || calendar.mode === "week"}
    <TimeGrid {days} events={calendar.events} />
  {:else if calendar.mode === "month"}
    <MonthGrid {days} events={calendar.events} />
  {:else}
    <AgendaList {days} events={calendar.events} />
  {/if}

  <p class="mt-2 text-xs text-fg-muted">{m.cal_drag_hint()} · {m.cal_shortcuts_hint()}</p>
</div>

{#if calendar.editor}
  {#key calendar.editor.key}
    <EventEditor editor={calendar.editor} />
  {/key}
{/if}
<ScopeBar />
