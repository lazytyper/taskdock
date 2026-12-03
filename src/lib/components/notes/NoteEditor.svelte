<script lang="ts">
  import { tick, untrack } from "svelte";
  import Archive from "@lucide/svelte/icons/archive";
  import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import Pin from "@lucide/svelte/icons/pin";
  import PinOff from "@lucide/svelte/icons/pin-off";
  import Star from "@lucide/svelte/icons/star";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import {
    commands,
    type NoteDetail,
    type NoteLinkRef,
    type NotePatch,
    type TagRef,
    type TaxonomyBundle,
  } from "../../bindings";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { call, errorMessage, IpcClientError } from "../../ipc/client";
  import { onDomainChanged } from "../../ipc/events";
  import { countTasks, toggleTaskAt } from "../../markdown/checklist";
  import { focus } from "../../stores/focus.svelte";
  import { notesUi, type EditorMode } from "../../stores/notes.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import { Autosave, type SaveState } from "../../utils/autosave";
  import CategoryPicker from "./CategoryPicker.svelte";
  import MarkdownEditor from "./MarkdownEditor.svelte";
  import MarkdownPreview from "./markdown/MarkdownPreview.svelte";
  import NoteLinks from "./NoteLinks.svelte";
  import SaveIndicator from "./SaveIndicator.svelte";
  import TagEditor from "./TagEditor.svelte";

  /** Entprellzeit des Autosave (Architektur: 400 ms). */
  const AUTOSAVE_DELAY_MS = 400;

  interface Props {
    noteId: string;
    taxonomy: TaxonomyBundle | null;
    ondeleted: () => void;
    onfiltertag?: (tag: TagRef) => void;
  }

  let { noteId, taxonomy, ondeleted, onfiltertag }: Props = $props();

  /** Zuletzt bekannter Serverstand */
  let note = $state<NoteDetail | null>(null);
  /** Lokale Eingabepuffer (können dem Serverstand voraus sein) */
  let title = $state("");
  let content = $state("");
  let loadError = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let saveState = $state<SaveState>("idle");
  let saveError = $state<string | null>(null);
  let confirmDelete = $state(false);
  let titleInput: HTMLInputElement | undefined = $state();
  let editor: MarkdownEditor | undefined = $state();

  let saver: Autosave<NotePatch> | null = null;
  /** Alle Schreibzugriffe dieser Notiz laufen nacheinander, damit Antworten nicht überholen. */
  let chain: Promise<unknown> = Promise.resolve();

  function enqueue<T>(task: () => Promise<T>): Promise<T> {
    const run = chain.then(task, task);
    chain = run.catch(() => undefined);
    return run;
  }

  /** Übernimmt einen Serverstand; Puffer nur, wenn sie lokal nicht verändert wurden. */
  function adopt(detail: NoteDetail) {
    const previous = note;
    note = detail;
    if (!previous || title === previous.title) title = detail.title;
    if (!previous || content === previous.content_md) content = detail.content_md;
  }

  function open(id: string): () => void {
    note = null;
    title = "";
    content = "";
    loadError = null;
    actionError = null;
    confirmDelete = false;
    saveState = "idle";
    saveError = null;
    pendingTitleFocus = null;
    chain = Promise.resolve();

    const current: Autosave<NotePatch> = new Autosave<NotePatch>({
      delayMs: AUTOSAVE_DELAY_MS,
      save: async (patch) => {
        const detail = await enqueue(() => call(() => commands.updateNote(id, patch)));
        if (saver === current) adopt(detail);
      },
      onStateChange: (state, err) => {
        if (saver !== current) return;
        saveState = state;
        saveError = err ? errorMessage(err) : null;
      },
    });
    saver = current;

    call(() => commands.getNote(id))
      .then((detail) => {
        if (saver !== current) return;
        adopt(detail);
        if (pendingTitleFocus !== null) {
          const select = pendingTitleFocus;
          pendingTitleFocus = null;
          void focusTitle(select);
        }
      })
      .catch((err: unknown) => {
        if (saver === current) loadError = errorMessage(err);
      });

    const unlisten = onDomainChanged(["note"], (payload) => {
      if (saver !== current || !payload.ids.includes(id) || current.dirty) return;
      call(() => commands.getNote(id))
        .then((detail) => {
          if (saver === current && !current.dirty) adopt(detail);
        })
        .catch((err: unknown) => {
          if (saver === current && err instanceof IpcClientError && err.code === "NotFound") ondeleted();
        });
    });

    return () => {
      unlisten();
      void current.dispose();
      if (saver === current) saver = null;
    };
  }

  $effect(() => {
    const id = noteId;
    return untrack(() => open(id));
  });

  export async function flush(): Promise<void> {
    await saver?.flush();
  }

  /** Wird die Notiz noch geladen, erfolgt der Fokus direkt nach dem Laden. */
  let pendingTitleFocus: boolean | null = null;

  export async function focusTitle(select = false): Promise<void> {
    if (!note) {
      pendingTitleFocus = select;
      return;
    }
    await tick();
    titleInput?.focus();
    if (select) titleInput?.select();
  }

  function onTitleInput(value: string) {
    title = value;
    if (value.trim() !== "") saver?.schedule({ title: value });
  }

  function onTitleBlur() {
    if (title.trim() === "" && note) title = note.title;
    void saver?.flush();
  }

  function onContentInput(value: string) {
    content = value;
    saver?.schedule({ content_md: value });
  }

  function setFlags(patch: Pick<NotePatch, "pinned" | "is_favorite" | "is_archived">) {
    if (!note || !saver) return;
    note = { ...note, ...patch } as NoteDetail;
    saver.schedule(patch);
    void saver.flush();
  }

  function toggleTask(line: number, checked: boolean) {
    const next = toggleTaskAt(content, line, checked);
    if (next === null) return;
    content = next;
    saver?.schedule({ content_md: next });
    void saver?.flush();
  }

  async function mutate(task: () => Promise<NoteDetail>): Promise<void> {
    const current = saver;
    actionError = null;
    try {
      const detail = await enqueue(task);
      if (saver === current) adopt(detail);
    } catch (err) {
      if (saver === current) actionError = errorMessage(err);
    }
  }

  const setCategory = (id: string | null) => mutate(() => call(() => commands.setNoteCategory(noteId, id)));
  const setTags = (names: string[]) => mutate(() => call(() => commands.setNoteTags(noteId, names)));
  const setLinks = (links: NoteLinkRef[]) => mutate(() => call(() => commands.setNoteLinks(noteId, links)));

  let creatingTask = $state(false);

  /** Speichert die Notiz, legt eine verknüpfte Aufgabe an und springt dorthin. */
  async function createLinkedTask(): Promise<void> {
    if (!note || creatingTask) return;
    creatingTask = true;
    actionError = null;
    try {
      await saver?.flush();
      const task = await enqueue(() => call(() => commands.createTaskFromNote(noteId, null)));
      const detail = await call(() => commands.getNote(noteId));
      adopt(detail);
      tasksStore.selectedId = task.id;
      tasksStore.expandedId = task.id;
      focus.open({ type: "task", id: task.id });
    } catch (err) {
      actionError = errorMessage(err);
    } finally {
      creatingTask = false;
    }
  }

  async function createCategory(name: string): Promise<void> {
    actionError = null;
    try {
      const category = await call(() => commands.upsertCategory({ id: null, name, color: null }));
      await setCategory(category.id);
    } catch (err) {
      const existing = taxonomy?.categories.find((c) => c.name.toLowerCase() === name.trim().toLowerCase());
      if (err instanceof IpcClientError && err.code === "Conflict" && existing) await setCategory(existing.id);
      else actionError = errorMessage(err);
    }
  }

  async function remove() {
    const current = saver;
    actionError = null;
    try {
      await current?.dispose();
      await enqueue(() => call(() => commands.deleteNote(noteId)));
      ondeleted();
    } catch (err) {
      actionError = errorMessage(err);
      confirmDelete = false;
    }
  }

  const tasks = $derived(countTasks(content));
  const modes: { id: EditorMode; label: () => string }[] = [
    { id: "edit", label: m.notes_mode_edit },
    { id: "split", label: m.notes_mode_split },
    { id: "preview", label: m.notes_mode_preview },
  ];
  const iconButton =
    "inline-flex size-8 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-muted hover:text-fg disabled:opacity-40";
  const fullDate = (iso: string) => formatDate(iso, { dateStyle: "medium", timeStyle: "short" });
</script>

{#if loadError}
  <p role="alert" class="m-4 rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
    {m.error_generic({ message: loadError })}
  </p>
{:else if !note}
  <p class="m-4 text-sm text-fg-muted">{m.loading()}</p>
{:else}
  <div class="flex h-full min-h-0 flex-col">
    <header class="flex items-start gap-2 border-b border-border px-4 pt-3 pb-2">
      <div class="min-w-0 flex-1">
        <input
          bind:this={titleInput}
          value={title}
          oninput={(e) => onTitleInput(e.currentTarget.value)}
          onblur={onTitleBlur}
          onkeydown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              editor?.focus();
            }
          }}
          maxlength={300}
          aria-label={m.notes_title_label()}
          title={m.notes_title_hint()}
          aria-invalid={title.trim() === ""}
          class="w-full rounded-md bg-transparent px-1 py-0.5 text-lg font-semibold outline-none focus:bg-surface-muted"
        />
        {#if title.trim() === ""}
          <p class="px-1 text-xs text-danger">{m.notes_title_required()}</p>
        {/if}
      </div>
      <div class="flex shrink-0 items-center gap-0.5 pt-1">
        <span class="mr-2"><SaveIndicator state={saveState} error={saveError} onretry={() => void saver?.flush()} /></span>
        <button
          type="button"
          class={iconButton}
          aria-pressed={note.pinned}
          title={note.pinned ? m.notes_unpin() : m.notes_pin()}
          aria-label={note.pinned ? m.notes_unpin() : m.notes_pin()}
          onclick={() => setFlags({ pinned: !note!.pinned })}
        >
          {#if note.pinned}<PinOff size={16} />{:else}<Pin size={16} />{/if}
        </button>
        <button
          type="button"
          class={iconButton}
          aria-pressed={note.is_favorite}
          title={note.is_favorite ? m.notes_unfavorite() : m.notes_favorite()}
          aria-label={note.is_favorite ? m.notes_unfavorite() : m.notes_favorite()}
          onclick={() => setFlags({ is_favorite: !note!.is_favorite })}
        >
          <Star size={16} class={note.is_favorite ? "fill-amber-400 text-amber-500" : ""} />
        </button>
        <button
          type="button"
          class={iconButton}
          title={note.is_archived ? m.notes_unarchive() : m.notes_archive()}
          aria-label={note.is_archived ? m.notes_unarchive() : m.notes_archive()}
          onclick={() => setFlags({ is_archived: !note!.is_archived })}
        >
          {#if note.is_archived}<ArchiveRestore size={16} />{:else}<Archive size={16} />{/if}
        </button>
        {#if confirmDelete}
          <span class="ml-1 inline-flex items-center gap-1 rounded-lg bg-danger-soft px-2 py-1 text-xs text-danger">
            {m.notes_delete_confirm()}
            <button type="button" class="font-semibold underline" onclick={remove}>{m.notes_delete_yes()}</button>
            <button type="button" class="underline" onclick={() => (confirmDelete = false)}>{m.notes_delete_no()}</button>
          </span>
        {:else}
          <button
            type="button"
            class="{iconButton} hover:text-danger"
            title={m.notes_delete()}
            aria-label={m.notes_delete()}
            onclick={() => (confirmDelete = true)}
          >
            <Trash2 size={16} />
          </button>
        {/if}
      </div>
    </header>

    <div class="flex flex-col gap-1.5 border-b border-border px-4 py-2">
      <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
        <CategoryPicker
          categories={taxonomy?.categories ?? []}
          value={note.category_id ?? null}
          onchange={(id) => void setCategory(id)}
          oncreate={createCategory}
        />
        <TagEditor
          tags={note.tags}
          suggestions={taxonomy?.tags ?? []}
          onchange={(names) => void setTags(names)}
          onselect={onfiltertag}
        />
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <NoteLinks links={note.links} onchange={(links) => void setLinks(links)} />
        <button
          type="button"
          disabled={creatingTask}
          title={m.notes_create_task_hint()}
          aria-label={m.notes_create_task()}
          onclick={() => void createLinkedTask()}
          class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-xs text-fg-muted hover:bg-surface-muted hover:text-fg disabled:opacity-40"
        >
          <ListTodo size={12} />
          {m.notes_create_task()}
        </button>
      </div>
      {#if actionError}
        <p role="alert" class="text-xs text-danger">{m.error_generic({ message: actionError })}</p>
      {/if}
    </div>

    {#if note.is_archived}
      <div class="flex items-center justify-between gap-2 bg-surface-muted px-4 py-1.5 text-xs text-fg-muted">
        <span>{m.notes_archived_banner()}</span>
        <button type="button" class="underline hover:text-fg" onclick={() => setFlags({ is_archived: false })}>
          {m.notes_unarchive()}
        </button>
      </div>
    {/if}

    <div class="flex items-center justify-between gap-3 px-4 py-1.5 text-xs text-fg-muted">
      <p class="flex flex-wrap gap-x-3">
        <span>{m.notes_created_at({ date: fullDate(note.created_at) })}</span>
        <span>{m.notes_updated_at({ date: fullDate(note.updated_at) })}</span>
        {#if tasks.total > 0}<span>{m.notes_tasks_progress({ done: tasks.done, total: tasks.total })}</span>{/if}
      </p>
      <div role="group" aria-label={m.notes_mode_label()} class="flex rounded-lg border border-border p-0.5">
        {#each modes as mode (mode.id)}
          <button
            type="button"
            aria-pressed={notesUi.editorMode === mode.id}
            onclick={() => (notesUi.editorMode = mode.id)}
            class="rounded-md px-2 py-0.5 {notesUi.editorMode === mode.id ? 'bg-accent-soft font-medium text-accent' : 'hover:text-fg'}"
          >
            {mode.label()}
          </button>
        {/each}
      </div>
    </div>

    <div
      class="grid min-h-0 flex-1 border-t border-border {notesUi.editorMode === 'split' ? 'grid-cols-2 divide-x divide-border' : 'grid-cols-1'}"
    >
      {#if notesUi.editorMode !== "preview"}
        <div class="min-h-0 overflow-y-auto px-4 py-3">
          <MarkdownEditor
            bind:this={editor}
            value={content}
            label={m.notes_content_label()}
            placeholder={m.notes_content_placeholder()}
            oninput={onContentInput}
            onblur={() => void saver?.flush()}
          />
        </div>
      {/if}
      {#if notesUi.editorMode !== "edit"}
        <div class="min-h-0 overflow-y-auto px-5 py-3 text-sm">
          <MarkdownPreview source={content} ontoggle={toggleTask} empty={m.notes_preview_empty()} />
        </div>
      {/if}
    </div>
  </div>
{/if}
