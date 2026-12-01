<script lang="ts">
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { commands, type EventSummary } from "../bindings";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { formatDate, m } from "../i18n/index.svelte";
  import { call } from "../ipc/client";
  import { onDomainChanged } from "../ipc/events";
  import { settings } from "../stores/settings.svelte";
  import { Resource } from "../stores/resource.svelte";
  import { addDays, buildMonthGrid, toLocalDateString, toUtcIso } from "../utils/dates";

  const today = new Date();
  let year = $state(today.getFullYear());
  let month = $state(today.getMonth());

  const grid = $derived(buildMonthGrid(year, month, settings.value.week_start, today));
  const weekdays = $derived(grid.slice(0, 7).map((d) => formatDate(d.date, { weekday: "short" })));

  const events = new Resource<EventSummary[]>(() => {
    const first = grid[0]!.date;
    const last = addDays(grid[grid.length - 1]!.date, 1);
    return call(() => commands.listEventsInRange(toUtcIso(first), toUtcIso(last)));
  }, ["event"]);

  // Lädt bei jedem Monatswechsel (der Loader liest `grid`) und bei Termin-Änderungen neu.
  $effect(() => {
    void events.reload();
  });
  $effect(() => onDomainChanged(["event"], () => void events.reload()));

  const eventsByDay = $derived.by(() => {
    const map = new Map<string, EventSummary[]>();
    for (const ev of events.data ?? []) {
      const key = toLocalDateString(new Date(ev.start_at));
      map.set(key, [...(map.get(key) ?? []), ev]);
    }
    return map;
  });

  function shift(delta: number) {
    const d = new Date(year, month + delta, 1);
    year = d.getFullYear();
    month = d.getMonth();
  }

  function goToday() {
    year = today.getFullYear();
    month = today.getMonth();
  }
</script>

<ViewHeader title={m.calendar_heading()} subtitle={formatDate(new Date(year, month, 1), { month: "long", year: "numeric" })}>
  {#snippet actions()}
    <button class="rounded-md border border-border p-1.5 hover:bg-surface-muted" aria-label={m.calendar_prev_month()} onclick={() => shift(-1)}>
      <ChevronLeft size={16} />
    </button>
    <button class="rounded-md border border-border px-2.5 py-1 text-sm hover:bg-surface-muted" onclick={goToday}>
      {m.calendar_today()}
    </button>
    <button class="rounded-md border border-border p-1.5 hover:bg-surface-muted" aria-label={m.calendar_next_month()} onclick={() => shift(1)}>
      <ChevronRight size={16} />
    </button>
  {/snippet}
</ViewHeader>

<div class="overflow-hidden rounded-xl border border-border bg-surface shadow-elevated">
  <div class="grid grid-cols-7 border-b border-border bg-surface-muted text-xs text-fg-muted">
    {#each weekdays as wd, i (i)}
      <div class="px-2 py-1.5">{wd}</div>
    {/each}
  </div>
  <div class="grid grid-cols-7 grid-rows-6">
    {#each grid as day (day.date.getTime())}
      {@const dayEvents = eventsByDay.get(toLocalDateString(day.date)) ?? []}
      <div class="min-h-20 border-r border-b border-border p-1.5 text-xs [&:nth-child(7n)]:border-r-0 {day.inMonth ? '' : 'bg-surface-muted/50 text-fg-muted'}">
        <span
          class="inline-flex size-6 items-center justify-center rounded-full {day.isToday ? 'bg-accent font-semibold text-accent-contrast' : ''}"
        >
          {day.date.getDate()}
        </span>
        {#each dayEvents.slice(0, 3) as ev (ev.id)}
          <p class="mt-0.5 truncate rounded bg-accent-soft px-1 text-accent">{ev.title}</p>
        {/each}
      </div>
    {/each}
  </div>
</div>
