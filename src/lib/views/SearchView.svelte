<script lang="ts">
  import Archive from "@lucide/svelte/icons/archive";
  import Clock from "@lucide/svelte/icons/clock";
  import LinkIcon from "@lucide/svelte/icons/link";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import NotebookPen from "@lucide/svelte/icons/notebook-pen";
  import SearchIcon from "@lucide/svelte/icons/search";
  import { commands, type ItemType, type SearchHit, type SearchSort } from "../bindings";
  import Panel from "../components/ui/Panel.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { formatDate, m } from "../i18n/index.svelte";
  import { itemTypeLabel } from "../i18n/labels";
  import { call, errorMessage, isTauri } from "../ipc/client";
  import { focus } from "../stores/focus.svelte";
  import { searchUi as ui } from "../stores/search.svelte";
  import { shell } from "../stores/shell.svelte";
  import { markedParts, type RangePreset } from "../utils/search-range";

  const DEBOUNCE_MS = 120;
  let hits = $state<SearchHit[]>([]);
  let error = $state<string | null>(null);
  let searchedFor = $state("");
  let loading = $state(false);
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let resultList: HTMLUListElement | undefined = $state();
  const backendAvailable = isTauri();
  let seq = 0;

  $effect(() => {
    void focus.searchFocusRequest;
    input?.focus();
    input?.select();
  });

  $effect(() => {
    const query = shell.searchQuery.trim();
    const filter = ui.filter(new Date());
    if (!backendAvailable || query === "") {
      hits = [];
      searchedFor = "";
      error = null;
      loading = false;
      return;
    }
    const current = ++seq;
    loading = true;
    const timer = setTimeout(() => {
      call(() => commands.searchGlobal(query, filter))
        .then((result) => {
          if (current !== seq) return;
          hits = result;
          searchedFor = query;
          error = null;
          active = 0;
        })
        .catch((err: unknown) => {
          if (current === seq) error = errorMessage(err);
        })
        .finally(() => {
          if (current === seq) loading = false;
        });
    }, DEBOUNCE_MS);
    return () => clearTimeout(timer);
  });

  function openHit(hit: SearchHit) {
    focus.open({ type: hit.item_type, id: hit.item_id, archived: hit.is_archived });
  }

  function onInputKeydown(event: KeyboardEvent) {
    if (hits.length === 0) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      active = (active + (event.key === "ArrowDown" ? 1 : -1) + hits.length) % hits.length;
      resultList?.querySelector(`[data-index="${active}"]`)?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter") {
      event.preventDefault();
      const hit = hits[active];
      if (hit) openHit(hit);
    }
  }

  const types: { id: ItemType; label: () => string }[] = [
    { id: "task", label: m.search_type_tasks },
    { id: "event", label: m.search_type_events },
    { id: "note", label: m.search_type_notes },
    { id: "link", label: m.search_type_links },
  ];
  const ranges: { id: RangePreset; label: () => string }[] = [
    { id: "any", label: m.search_range_any },
    { id: "today", label: m.search_range_today },
    { id: "7d", label: m.search_range_7d },
    { id: "30d", label: m.search_range_30d },
    { id: "365d", label: m.search_range_365d },
    { id: "custom", label: m.search_range_custom },
  ];
  const sorts: { id: SearchSort; label: () => string }[] = [
    { id: "relevance", label: m.search_sort_relevance },
    { id: "date", label: m.search_sort_date },
  ];

  const chip = (on: boolean) =>
    `rounded-full border px-2.5 py-0.5 text-xs transition-colors ${
      on ? "border-accent bg-accent-soft text-accent" : "border-border text-fg-muted hover:text-fg"
    }`;
  const control =
    "h-7 rounded-md border border-border bg-surface px-1.5 text-xs text-fg outline-none focus:border-accent";
  const hasFilters = $derived(
    ui.types.length > 0 || ui.range !== "any" || !ui.includeArchived || ui.sort !== "relevance",
  );
</script>

{#snippet marked(value: string)}{#each markedParts(value) as part, i (i)}{#if part.hit}<mark
        class="rounded bg-accent-soft px-0.5 text-accent">{part.text}</mark
      >{:else}{part.text}{/if}{/each}{/snippet}

<ViewHeader title={m.search_heading()} subtitle={m.search_hint()} />

<div class="mb-3 flex items-center gap-2 rounded-xl border border-border bg-surface px-3 focus-within:border-accent">
  <SearchIcon size={16} class="text-fg-muted" />
  <!-- svelte-ignore a11y_autofocus -->
  <input
    bind:this={input}
    type="search"
    autofocus
    bind:value={shell.searchQuery}
    onkeydown={onInputKeydown}
    placeholder={m.search_placeholder()}
    aria-label={m.search_heading()}
    aria-controls="search-results"
    aria-activedescendant={hits.length > 0 ? `search-hit-${active}` : undefined}
    class="h-10 flex-1 bg-transparent outline-none placeholder:text-fg-muted"
  />
  {#if loading}<span class="text-xs text-fg-muted">{m.search_loading()}</span>{/if}
  <kbd class="hidden rounded border border-border px-1.5 py-0.5 text-[11px] text-fg-muted md:inline">Strg+F</kbd>
</div>

<div class="mb-4 flex flex-wrap items-center gap-x-4 gap-y-2" role="group" aria-label={m.search_filters()}>
  <div class="flex items-center gap-1.5" role="group" aria-label={m.search_filter_type()}>
    <button type="button" class={chip(ui.types.length === 0)} aria-pressed={ui.types.length === 0} onclick={() => (ui.types = [])}>
      {m.search_type_all()}
    </button>
    {#each types as t (t.id)}
      <button type="button" class={chip(ui.types.includes(t.id))} aria-pressed={ui.types.includes(t.id)} onclick={() => ui.toggleType(t.id)}>
        {t.label()}
      </button>
    {/each}
  </div>
  <label class="flex items-center gap-1.5 text-xs text-fg-muted">
    {m.search_filter_range()}
    <select class={control} value={ui.range} onchange={(e) => (ui.range = e.currentTarget.value as RangePreset)}>
      {#each ranges as r (r.id)}<option value={r.id}>{r.label()}</option>{/each}
    </select>
  </label>
  {#if ui.range === "custom"}
    <label class="flex items-center gap-1 text-xs text-fg-muted">
      {m.search_range_from()}
      <input type="date" class={control} bind:value={ui.customFrom} max={ui.customTo || undefined} />
    </label>
    <label class="flex items-center gap-1 text-xs text-fg-muted">
      {m.search_range_to()}
      <input type="date" class={control} bind:value={ui.customTo} min={ui.customFrom || undefined} />
    </label>
  {/if}
  <label class="flex items-center gap-1.5 text-xs text-fg-muted">
    {m.search_sort()}
    <select class={control} value={ui.sort} onchange={(e) => (ui.sort = e.currentTarget.value as SearchSort)}>
      {#each sorts as s (s.id)}<option value={s.id}>{s.label()}</option>{/each}
    </select>
  </label>
  <label class="flex items-center gap-1.5 text-xs text-fg-muted">
    <input type="checkbox" bind:checked={ui.includeArchived} class="accent-[var(--color-accent)]" />
    {m.search_include_archived()}
  </label>
  {#if hasFilters}
    <button type="button" class="text-xs text-fg-muted underline hover:text-fg" onclick={() => ui.reset()}>
      {m.search_reset_filters()}
    </button>
  {/if}
</div>

{#if !backendAvailable}
  <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
{:else if error}
  <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">{m.error_generic({ message: error })}</p>
{:else if searchedFor && hits.length === 0}
  <p class="text-sm text-fg-muted">{m.search_no_results({ query: searchedFor })}</p>
{:else if hits.length > 0}
  <p class="mb-2 text-xs text-fg-muted" aria-live="polite">{m.search_result_count({ count: hits.length })}</p>
  <Panel>
    <ul id="search-results" role="listbox" aria-label={m.search_results()} bind:this={resultList}>
      {#each hits as hit, i (`${hit.item_type}:${hit.item_id}`)}
        <li
          id="search-hit-{i}"
          data-index={i}
          role="option"
          aria-selected={i === active}
          class="border-b border-border last:border-b-0"
        >
          <button
            type="button"
            tabindex="-1"
            onclick={() => openHit(hit)}
            onmouseenter={() => (active = i)}
            class="flex w-full items-start gap-3 rounded-lg px-2 py-2 text-left {i === active ? 'bg-surface-muted' : ''}"
          >
            <span class="mt-0.5 text-fg-muted" aria-hidden="true">
              {#if hit.item_type === "task"}<ListTodo size={15} />{:else if hit.item_type === "event"}<Clock
                size={15}
                />{:else if hit.item_type === "link"}<LinkIcon size={15} />{:else}<NotebookPen size={15} />{/if}
            </span>
            <span class="min-w-0 flex-1">
              <span class="flex flex-wrap items-center gap-2">
                <span class="rounded bg-surface-muted px-1.5 text-[11px] text-fg-muted">{itemTypeLabel(hit.item_type)}</span>
                <span class="font-medium">{@render marked(hit.title_highlighted)}</span>
                {#if hit.is_archived}
                  <span class="inline-flex items-center gap-0.5 text-[11px] text-fg-muted">
                    <Archive size={11} />{hit.item_type === "task" ? m.search_done() : m.search_archived()}
                  </span>
                {/if}
              </span>
              {#if hit.snippet}
                <span class="mt-0.5 block text-xs text-fg-muted">{@render marked(hit.snippet)}</span>
              {/if}
            </span>
            <time class="shrink-0 text-xs text-fg-muted" datetime={hit.item_date}>
              {formatDate(hit.item_date, { dateStyle: "medium" })}
            </time>
          </button>
        </li>
      {/each}
    </ul>
  </Panel>
{/if}
