<script lang="ts">
  import { tick, untrack } from "svelte";
  import LinkIcon from "@lucide/svelte/icons/link";
  import Plus from "@lucide/svelte/icons/plus";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Star from "@lucide/svelte/icons/star";
  import {
    commands,
    type LinkCategory,
    type LinkFilter,
    type LinkSort,
    type LinkSummary,
    type TaxonomyBundle,
  } from "../bindings";
  import LinkDetail from "../components/links/LinkDetail.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { linkCategoryLabel } from "../i18n/labels";
  import { call, errorMessage } from "../ipc/client";
  import { keymap } from "../keyboard/keymap.svelte";
  import { focus } from "../stores/focus.svelte";
  import {
    linksUi as ui,
    matchesLinkQuickFilter,
    type LinkListMode,
  } from "../stores/links.svelte";
  import { Resource } from "../stores/resource.svelte";

  let listFilter: LinkFilter = ui.filter;
  const links = new Resource<LinkSummary[]>(() => call(() => commands.listLinks(listFilter)), ["link"]);
  const taxonomy = new Resource<TaxonomyBundle>(() => call(() => commands.listTaxonomy()), ["taxonomy", "link"]);
  let createError = $state<string | null>(null);
  let draftUrl = $state("");
  let draftTitle = $state("");
  let listElement: HTMLUListElement | undefined = $state();

  $effect(() => {
    listFilter = ui.filter;
    return untrack(() => links.start());
  });
  $effect(() => taxonomy.start());

  $effect(() => {
    if (focus.target?.type !== "link") return;
    untrack(() => {
      const target = focus.take("link");
      if (!target) return;
      ui.quickFilter = "";
      ui.query = "";
      ui.creating = false;
      ui.selectedId = target.id;
    });
  });

  const visible = $derived((links.data ?? []).filter((l) => matchesLinkQuickFilter(l, ui.quickFilter)));

  const listModes: { id: LinkListMode; label: () => string }[] = [
    { id: "all", label: m.links_mode_all },
    { id: "favorites", label: m.links_mode_favorites },
  ];
  const sorts: { id: LinkSort; label: () => string }[] = [
    { id: "updated", label: m.links_sort_updated },
    { id: "created", label: m.links_sort_created },
    { id: "title", label: m.links_sort_title },
  ];
  const categories: LinkCategory[] = [
    "youtube_video",
    "social_post",
    "song",
    "webpage",
    "article",
    "other",
  ];

  function select(id: string | null) {
    ui.creating = false;
    ui.selectedId = id;
  }

  function startCreate() {
    createError = null;
    draftUrl = "";
    draftTitle = "";
    ui.selectedId = null;
    ui.creating = true;
  }

  async function createLink() {
    createError = null;
    const url = draftUrl.trim();
    if (!url) {
      createError = m.links_url_required();
      return;
    }
    try {
      const link = await call(() =>
        commands.createLink({
          url,
          title: draftTitle.trim() || null,
          description: null,
          category: null,
          tags: null,
          relations: null,
          is_favorite: ui.mode === "favorites" ? true : null,
        }),
      );
      ui.creating = false;
      ui.quickFilter = "";
      ui.query = "";
      ui.selectedId = link.id;
      await tick();
    } catch (err) {
      createError = errorMessage(err);
    }
  }

  function onListKeydown(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const index = visible.findIndex((l) => l.id === ui.selectedId);
    const next =
      visible[
        event.key === "ArrowDown" ? Math.min(index + 1, visible.length - 1) : Math.max(index - 1, 0)
      ];
    if (!next) return;
    select(next.id);
    listElement?.querySelector<HTMLButtonElement>(`[data-link-id="${next.id}"]`)?.focus();
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (keymap.matches(event, "new_entry")) {
      event.preventDefault();
      startCreate();
    }
  }

  const selectClass =
    "h-7 min-w-0 flex-1 rounded-md border border-border bg-surface px-1.5 text-xs text-fg outline-none focus:border-accent";
  const fieldClass =
    "w-full rounded-md border border-border bg-bg px-2.5 py-1.5 text-sm outline-none focus:border-accent";
</script>

<svelte:window onkeydown={onWindowKeydown} />

<div class="flex h-full min-h-0 flex-col">
  <ViewHeader title={m.links_heading()}>
    {#snippet actions()}
      <button
        type="button"
        onclick={startCreate}
        disabled={!links.backendAvailable}
        title={`${m.links_new()} (Strg+N)`}
        class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast disabled:opacity-40"
      >
        <Plus size={15} />
        {m.links_new()}
      </button>
    {/snippet}
  </ViewHeader>

  {#if createError && !ui.creating}
    <p role="alert" class="mb-3 rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
      {m.error_generic({ message: createError })}
    </p>
  {/if}

  {#if !links.backendAvailable}
    <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
  {:else}
    <div class="grid min-h-0 flex-1 grid-cols-[minmax(240px,300px)_1fr] gap-4">
      <section
        aria-label={m.links_list_label()}
        class="flex min-h-0 flex-col rounded-xl border border-border bg-surface shadow-elevated"
      >
        <div class="flex flex-col gap-2 border-b border-border p-2">
          <div
            role="group"
            aria-label={m.links_list_mode()}
            class="grid grid-cols-2 rounded-lg bg-surface-muted p-0.5 text-xs"
          >
            {#each listModes as mode (mode.id)}
              <button
                type="button"
                aria-pressed={ui.mode === mode.id}
                onclick={() => (ui.mode = mode.id)}
                class="rounded-md px-2 py-1 {ui.mode === mode.id
                  ? 'bg-surface font-medium text-fg shadow-sm'
                  : 'text-fg-muted hover:text-fg'}"
              >
                {mode.label()}
              </button>
            {/each}
          </div>
          <div class="flex items-center gap-1.5 rounded-md border border-border px-2 focus-within:border-accent">
            <SearchIcon size={13} class="text-fg-muted" />
            <input
              type="search"
              value={ui.query}
              oninput={(e) => {
                ui.query = e.currentTarget.value;
                ui.quickFilter = e.currentTarget.value;
              }}
              placeholder={m.links_quick_filter()}
              aria-label={m.links_quick_filter()}
              class="h-7 min-w-0 flex-1 bg-transparent text-xs outline-none placeholder:text-fg-muted"
            />
          </div>
          <div class="flex gap-1.5">
            <select
              class={selectClass}
              aria-label={m.links_category_filter()}
              value={ui.category ?? ""}
              onchange={(e) =>
                (ui.category = (e.currentTarget.value || null) as LinkCategory | null)}
            >
              <option value="">{m.links_all_categories()}</option>
              {#each categories as c (c)}
                <option value={c}>{linkCategoryLabel(c)}</option>
              {/each}
            </select>
            <select
              class={selectClass}
              aria-label={m.links_tag()}
              value={ui.tagId ?? ""}
              onchange={(e) => (ui.tagId = e.currentTarget.value || null)}
            >
              <option value="">{m.links_all_tags()}</option>
              {#each taxonomy.data?.tags ?? [] as t (t.id)}
                <option value={t.id}>#{t.name}</option>
              {/each}
            </select>
          </div>
          <select
            class={selectClass}
            aria-label={m.links_sort()}
            value={ui.sort}
            onchange={(e) => (ui.sort = e.currentTarget.value as LinkSort)}
          >
            {#each sorts as s (s.id)}
              <option value={s.id}>{m.links_sort()}: {s.label()}</option>
            {/each}
          </select>
        </div>

        <div class="min-h-0 flex-1 overflow-y-auto p-1.5">
          {#if links.error}
            <p role="alert" class="p-2 text-sm text-danger">{m.error_generic({ message: links.error })}</p>
          {:else if links.data === null}
            <p class="p-2 text-sm text-fg-muted">{m.loading()}</p>
          {:else if visible.length === 0}
            <p class="p-2 text-sm text-fg-muted">
              {ui.quickFilter || ui.category || ui.tagId
                ? m.links_no_match()
                : ui.mode === "favorites"
                  ? m.links_favorites_empty()
                  : m.links_empty()}
            </p>
          {:else}
            <ul bind:this={listElement} class="flex flex-col gap-0.5">
              {#each visible as link (link.id)}
                <li>
                  <button
                    type="button"
                    data-link-id={link.id}
                    onclick={() => select(link.id)}
                    onkeydown={onListKeydown}
                    aria-current={link.id === ui.selectedId ? "true" : undefined}
                    class="flex w-full flex-col gap-0.5 rounded-lg px-2.5 py-2 text-left transition-colors
                      {link.id === ui.selectedId
                        ? 'bg-accent-soft text-accent'
                        : 'hover:bg-surface-muted'}"
                  >
                    <span class="flex items-center gap-1.5">
                      {#if link.is_favorite}
                        <Star size={11} class="shrink-0 fill-current" />
                      {/if}
                      <span class="truncate text-sm font-medium">{link.title}</span>
                    </span>
                    <span class="truncate font-mono text-[11px] opacity-70">{link.url}</span>
                    <span class="text-[10px] opacity-60">
                      {linkCategoryLabel(link.category)}
                      {#if link.relation_count > 0}
                        · {m.links_relation_count({ count: link.relation_count })}
                      {/if}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </section>

      <section
        aria-label={m.links_detail_label()}
        class="min-h-0 overflow-hidden rounded-xl border border-border bg-surface shadow-elevated"
      >
        {#if ui.creating}
          <div class="flex h-full flex-col gap-3 p-4">
            <h2 class="text-base font-semibold">{m.links_new()}</h2>
            {#if createError}
              <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">{createError}</p>
            {/if}
            <label class="block text-xs font-medium text-fg-muted">
              {m.links_url()}
              <input class="{fieldClass} mt-1 font-mono text-xs" bind:value={draftUrl} placeholder="https://" />
            </label>
            <label class="block text-xs font-medium text-fg-muted">
              {m.links_title()}
              <input class="{fieldClass} mt-1" bind:value={draftTitle} placeholder={m.links_untitled()} />
            </label>
            <div class="flex gap-2">
              <button
                type="button"
                onclick={createLink}
                class="rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast"
              >
                {m.links_create()}
              </button>
              <button
                type="button"
                onclick={() => (ui.creating = false)}
                class="rounded-lg border border-border px-3 py-1.5 text-sm"
              >
                {m.capture_edit_cancel()}
              </button>
            </div>
          </div>
        {:else if ui.selectedId}
          <LinkDetail
            linkId={ui.selectedId}
            taxonomy={taxonomy.data}
            ondeleted={() => (ui.selectedId = null)}
            onfiltertag={(tag) => (ui.tagId = tag.id)}
          />
        {:else}
          <div class="flex h-full flex-col items-center justify-center gap-3 p-8 text-center text-fg-muted">
            <LinkIcon size={32} />
            <p class="text-sm">{m.links_select_hint()}</p>
            <button type="button" onclick={startCreate} class="text-sm text-accent underline">{m.links_new()}</button>
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>
