<script lang="ts">
  import { tick, untrack } from "svelte";
  import NotebookPen from "@lucide/svelte/icons/notebook-pen";
  import Plus from "@lucide/svelte/icons/plus";
  import SearchIcon from "@lucide/svelte/icons/search";
  import { commands, type NoteFilter, type NoteSort, type NoteSummary, type TaxonomyBundle } from "../bindings";
  import NoteEditor from "../components/notes/NoteEditor.svelte";
  import NoteListItem from "../components/notes/NoteListItem.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call, errorMessage } from "../ipc/client";
import { keymap } from "../keyboard/keymap.svelte";
  import { focus } from "../stores/focus.svelte";
  import { matchesQuickFilter, notesUi as ui, type NoteListMode } from "../stores/notes.svelte";
  import { Resource } from "../stores/resource.svelte";

  let listFilter: NoteFilter = ui.filter;
  const notes = new Resource<NoteSummary[]>(() => call(() => commands.listNotes(listFilter)), ["note"]);
  const taxonomy = new Resource<TaxonomyBundle>(() => call(() => commands.listTaxonomy()), ["taxonomy", "note"]);
  let editor: NoteEditor | undefined = $state();
  let createError = $state<string | null>(null);
  let listElement: HTMLUListElement | undefined = $state();

  $effect(() => {
    listFilter = ui.filter;
    return untrack(() => notes.start());
  });
  $effect(() => taxonomy.start());

  $effect(() => {
    if (focus.target?.type !== "note") return;
    untrack(() => {
      const target = focus.take("note");
      if (!target) return;
      if (target.archived) ui.mode = "archive";
      else if (ui.mode === "archive") ui.mode = "active";
      ui.quickFilter = "";
      ui.selectedId = target.id;
    });
  });

  const visible = $derived((notes.data ?? []).filter((n) => matchesQuickFilter(n, ui.quickFilter)));
  const categories = $derived(new Map((taxonomy.data?.categories ?? []).map((c) => [c.id, c])));

  const listModes: { id: NoteListMode; label: () => string }[] = [
    { id: "active", label: m.notes_mode_active },
    { id: "favorites", label: m.notes_mode_favorites },
    { id: "archive", label: m.notes_mode_archive },
  ];
  const sorts: { id: NoteSort; label: () => string }[] = [
    { id: "updated", label: m.notes_sort_updated },
    { id: "created", label: m.notes_sort_created },
    { id: "title", label: m.notes_sort_title },
  ];

  async function select(id: string | null) {
    if (id === ui.selectedId) return;
    await editor?.flush();
    ui.selectedId = id;
  }

  async function createNote() {
    createError = null;
    await editor?.flush();
    const tag = taxonomy.data?.tags.find((t) => t.id === ui.tagId);
    try {
      const note = await call(() =>
        commands.createNote({
          title: m.notes_untitled(),
          content_md: null,
          category_id: ui.categoryId,
          tags: tag ? [tag.name] : null,
          links: null,
          pinned: null,
          is_favorite: ui.mode === "favorites" ? true : null,
          linked_date: null,
        }),
      );
      if (ui.mode === "archive") ui.mode = "active";
      ui.quickFilter = "";
      ui.selectedId = note.id;
      await tick();
      await editor?.focusTitle(true);
    } catch (err) {
      createError = errorMessage(err);
    }
  }

  function onListKeydown(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const index = visible.findIndex((n) => n.id === ui.selectedId);
    const next = visible[event.key === "ArrowDown" ? Math.min(index + 1, visible.length - 1) : Math.max(index - 1, 0)];
    if (!next) return;
    void select(next.id).then(() => {
      listElement?.querySelector<HTMLButtonElement>(`[data-note-id="${next.id}"]`)?.focus();
    });
  }

  function onWindowKeydown(event: KeyboardEvent) {
    const ctrl = event.ctrlKey || event.metaKey;
    if (event.key === "F2" && !ctrl && !event.altKey && ui.selectedId) {
      event.preventDefault();
      void editor?.focusTitle(true);
    } else if (keymap.matches(event, "new_entry")) {
      event.preventDefault();
      void createNote();
    } else if (ctrl && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "s") {
      event.preventDefault();
      void editor?.flush();
    }
  }

  function onVisibilityChange() {
    if (document.visibilityState === "hidden") void editor?.flush();
  }

  const selectClass =
    "h-7 min-w-0 flex-1 rounded-md border border-border bg-surface px-1.5 text-xs text-fg outline-none focus:border-accent";
</script>

<svelte:window onkeydown={onWindowKeydown} onpagehide={() => void editor?.flush()} />
<svelte:document onvisibilitychange={onVisibilityChange} />

<div class="flex h-full min-h-0 flex-col">
  <ViewHeader title={m.notes_heading()} subtitle={m.notes_shortcuts_hint()}>
    {#snippet actions()}
      <button
        type="button"
        onclick={createNote}
        disabled={!notes.backendAvailable}
        title={`${m.notes_new()} (Strg+N)`}
        class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast disabled:opacity-40"
      >
        <Plus size={15} />
        {m.notes_new()}
      </button>
    {/snippet}
  </ViewHeader>

  {#if createError}
    <p role="alert" class="mb-3 rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
      {m.error_generic({ message: createError })}
    </p>
  {/if}

  {#if !notes.backendAvailable}
    <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
  {:else}
    <div class="grid min-h-0 flex-1 grid-cols-[minmax(240px,300px)_1fr] gap-4">
      <section
        aria-label={m.notes_list_label()}
        class="flex min-h-0 flex-col rounded-xl border border-border bg-surface shadow-elevated"
      >
        <div class="flex flex-col gap-2 border-b border-border p-2">
          <div role="group" aria-label={m.notes_list_mode()} class="grid grid-cols-3 rounded-lg bg-surface-muted p-0.5 text-xs">
            {#each listModes as mode (mode.id)}
              <button
                type="button"
                aria-pressed={ui.mode === mode.id}
                onclick={() => (ui.mode = mode.id)}
                class="rounded-md px-2 py-1 {ui.mode === mode.id ? 'bg-surface font-medium text-fg shadow-sm' : 'text-fg-muted hover:text-fg'}"
              >
                {mode.label()}
              </button>
            {/each}
          </div>
          <div class="flex items-center gap-1.5 rounded-md border border-border px-2 focus-within:border-accent">
            <SearchIcon size={13} class="text-fg-muted" />
            <input
              type="search"
              bind:value={ui.quickFilter}
              placeholder={m.notes_quick_filter()}
              aria-label={m.notes_quick_filter()}
              class="h-7 min-w-0 flex-1 bg-transparent text-xs outline-none placeholder:text-fg-muted"
            />
          </div>
          <div class="flex gap-1.5">
            <select
              class={selectClass}
              aria-label={m.notes_category()}
              value={ui.categoryId ?? ""}
              onchange={(e) => (ui.categoryId = e.currentTarget.value || null)}
            >
              <option value="">{m.notes_all_categories()}</option>
              {#each taxonomy.data?.categories ?? [] as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
            </select>
            <select
              class={selectClass}
              aria-label={m.notes_tag()}
              value={ui.tagId ?? ""}
              onchange={(e) => (ui.tagId = e.currentTarget.value || null)}
            >
              <option value="">{m.notes_all_tags()}</option>
              {#each taxonomy.data?.tags ?? [] as t (t.id)}<option value={t.id}>#{t.name}</option>{/each}
            </select>
          </div>
          <select
            class={selectClass}
            aria-label={m.notes_sort()}
            value={ui.sort}
            onchange={(e) => (ui.sort = e.currentTarget.value as NoteSort)}
          >
            {#each sorts as s (s.id)}<option value={s.id}>{m.notes_sort()}: {s.label()}</option>{/each}
          </select>
        </div>

        <div class="min-h-0 flex-1 overflow-y-auto p-1.5">
          {#if notes.error}
            <p role="alert" class="p-2 text-sm text-danger">{m.error_generic({ message: notes.error })}</p>
          {:else if notes.data === null}
            <p class="p-2 text-sm text-fg-muted">{m.loading()}</p>
          {:else if visible.length === 0}
            <p class="p-2 text-sm text-fg-muted">
              {ui.quickFilter || ui.categoryId || ui.tagId
                ? m.notes_no_match()
                : ui.mode === "archive"
                  ? m.notes_archive_empty()
                  : ui.mode === "favorites"
                    ? m.notes_favorites_empty()
                    : m.notes_empty()}
            </p>
          {:else}
            <ul bind:this={listElement} class="flex flex-col gap-0.5">
              {#each visible as note (note.id)}
                <NoteListItem
                  {note}
                  onkeydown={onListKeydown}
                  category={note.category_id ? (categories.get(note.category_id) ?? null) : null}
                  selected={note.id === ui.selectedId}
                  onselect={() => void select(note.id)}
                />
              {/each}
            </ul>
          {/if}
        </div>
      </section>

      <section
        aria-label={m.notes_editor_label()}
        class="min-h-0 overflow-hidden rounded-xl border border-border bg-surface shadow-elevated"
      >
        {#if ui.selectedId}
          <NoteEditor
            bind:this={editor}
            noteId={ui.selectedId}
            taxonomy={taxonomy.data}
            ondeleted={() => (ui.selectedId = null)}
            onfiltertag={(tag) => (ui.tagId = tag.id)}
          />
        {:else}
          <div class="flex h-full flex-col items-center justify-center gap-3 p-8 text-center text-fg-muted">
            <NotebookPen size={32} />
            <p class="text-sm">{m.notes_select_hint()}</p>
            <button type="button" onclick={createNote} class="text-sm text-accent underline">{m.notes_new()}</button>
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>
