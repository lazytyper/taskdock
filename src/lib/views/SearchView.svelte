<script lang="ts">
  import SearchIcon from "@lucide/svelte/icons/search";
  import { commands, type SearchHit } from "../bindings";
  import Panel from "../components/ui/Panel.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { itemTypeLabel } from "../i18n/labels";
  import { call, errorMessage, isTauri } from "../ipc/client";
  import { shell } from "../stores/shell.svelte";

  const DEBOUNCE_MS = 150;
  let hits = $state<SearchHit[]>([]);
  let error = $state<string | null>(null);
  let searchedFor = $state("");
  const backendAvailable = isTauri();

  $effect(() => {
    const query = shell.searchQuery.trim();
    if (!backendAvailable || query === "") {
      hits = [];
      searchedFor = "";
      return;
    }
    const timer = setTimeout(() => {
      call(() => commands.searchGlobal(query, null))
        .then((result) => {
          hits = result;
          searchedFor = query;
          error = null;
        })
        .catch((err: unknown) => (error = errorMessage(err)));
    }, DEBOUNCE_MS);
    return () => clearTimeout(timer);
  });

  /** Zerlegt den FTS5-Snippet anhand der Marker \u0002/\u0003 in Text- und Treffer-Teile. */
  function snippetParts(snippet: string): { text: string; hit: boolean }[] {
    const parts: { text: string; hit: boolean }[] = [];
    for (const [i, chunk] of snippet.split("\u0002").entries()) {
      if (i === 0) {
        if (chunk) parts.push({ text: chunk, hit: false });
        continue;
      }
      const [hit = "", rest = ""] = chunk.split("\u0003");
      parts.push({ text: hit, hit: true });
      if (rest) parts.push({ text: rest, hit: false });
    }
    return parts;
  }
</script>

<ViewHeader title={m.search_heading()} subtitle={m.search_hint()} />

<div class="mb-4 flex items-center gap-2 rounded-xl border border-border bg-surface px-3 focus-within:border-accent">
  <SearchIcon size={16} class="text-fg-muted" />
  <!-- svelte-ignore a11y_autofocus -->
  <input
    type="search"
    autofocus
    bind:value={shell.searchQuery}
    placeholder={m.search_placeholder()}
    aria-label={m.search_heading()}
    class="h-10 flex-1 bg-transparent outline-none placeholder:text-fg-muted"
  />
</div>

{#if !backendAvailable}
  <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
{:else if error}
  <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">{m.error_generic({ message: error })}</p>
{:else if searchedFor && hits.length === 0}
  <p class="text-sm text-fg-muted">{m.search_no_results({ query: searchedFor })}</p>
{:else if hits.length > 0}
  <Panel>
    <ul>
      {#each hits as hit (`${hit.item_type}:${hit.item_id}`)}
        <li class="border-b border-border py-2 last:border-b-0">
          <p class="flex items-center gap-2">
            <span class="rounded bg-surface-muted px-1.5 text-[11px] text-fg-muted">{itemTypeLabel(hit.item_type)}</span>
            <span class="font-medium">{hit.title}</span>
          </p>
          {#if hit.snippet}
            <p class="mt-0.5 text-xs text-fg-muted">
              {#each snippetParts(hit.snippet) as part, i (i)}
                {#if part.hit}<mark class="rounded bg-accent-soft px-0.5 text-accent">{part.text}</mark>{:else}{part.text}{/if}
              {/each}
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  </Panel>
{/if}
