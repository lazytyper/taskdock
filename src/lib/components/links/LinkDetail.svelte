<script lang="ts">
  import { untrack } from "svelte";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import NotebookPen from "@lucide/svelte/icons/notebook-pen";
  import Star from "@lucide/svelte/icons/star";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import {
    commands,
    type LinkCategory,
    type LinkDetail,
    type LinkRelationRef,
    type TaxonomyBundle,
  } from "../../bindings";
  import { m } from "../../i18n/index.svelte";
  import { linkCategoryLabel } from "../../i18n/labels";
  import { call, errorMessage } from "../../ipc/client";
  import { openExternal } from "../../ipc/opener";
  import { focus } from "../../stores/focus.svelte";
  import { Resource } from "../../stores/resource.svelte";
  import TagEditor from "../notes/TagEditor.svelte";
  import LinkRelations from "./LinkRelations.svelte";

  interface Props {
    linkId: string;
    taxonomy: TaxonomyBundle | null;
    ondeleted: () => void;
    onfiltertag?: (tag: { id: string }) => void;
  }

  let { linkId, taxonomy, ondeleted, onfiltertag }: Props = $props();

  const detail = new Resource<LinkDetail>(() => call(() => commands.getLink(linkId)), ["link", "taxonomy", "note", "task"]);
  let error = $state<string | null>(null);
  let title = $state("");
  let url = $state("");
  let description = $state("");
  let category = $state<LinkCategory>("webpage");
  let dirty = $state(false);

  $effect(() => {
    void linkId;
    return untrack(() => detail.start());
  });

  $effect(() => {
    const d = detail.data;
    if (!d || dirty) return;
    title = d.title;
    url = d.url;
    description = d.description;
    category = d.category;
  });

  const categories: LinkCategory[] = [
    "youtube_video",
    "social_post",
    "song",
    "webpage",
    "article",
    "other",
  ];

  async function mutate(fn: () => Promise<LinkDetail>) {
    error = null;
    try {
      const updated = await fn();
      detail.data = updated;
      dirty = false;
      title = updated.title;
      url = updated.url;
      description = updated.description;
      category = updated.category;
    } catch (err) {
      error = errorMessage(err);
    }
  }

  async function save() {
    if (!detail.data) return;
    await mutate(() =>
      call(() =>
        commands.updateLink(linkId, {
          title,
          url,
          description,
          category,
          is_favorite: null,
        }),
      ),
    );
  }

  async function toggleFavorite() {
    if (!detail.data) return;
    await mutate(() =>
      call(() =>
        commands.updateLink(linkId, {
          title: null,
          url: null,
          description: null,
          category: null,
          is_favorite: !detail.data!.is_favorite,
        }),
      ),
    );
  }

  async function setTags(names: string[]) {
    await mutate(() => call(() => commands.setLinkTags(linkId, names)));
  }

  async function setRelations(relations: LinkRelationRef[]) {
    await mutate(() => call(() => commands.setLinkRelations(linkId, relations)));
  }

  async function createNote() {
    error = null;
    try {
      const note = await call(() => commands.createNoteFromLink(linkId));
      focus.open({ type: "note", id: note.id });
    } catch (err) {
      error = errorMessage(err);
    }
  }

  async function createTask() {
    error = null;
    try {
      const task = await call(() => commands.createTaskFromLink(linkId));
      focus.open({ type: "task", id: task.id });
    } catch (err) {
      error = errorMessage(err);
    }
  }

  async function remove() {
    if (!detail.data) return;
    if (!confirm(m.links_delete_confirm({ title: detail.data.title }))) return;
    error = null;
    try {
      await call(() => commands.deleteLink(linkId));
      ondeleted();
    } catch (err) {
      error = errorMessage(err);
    }
  }

  const fieldClass =
    "w-full rounded-md border border-border bg-bg px-2.5 py-1.5 text-sm outline-none focus:border-accent";
</script>

{#if detail.error}
  <p role="alert" class="p-4 text-sm text-danger">{m.error_generic({ message: detail.error })}</p>
{:else if !detail.data}
  <p class="p-4 text-sm text-fg-muted">{m.loading()}</p>
{:else}
  <div class="flex h-full min-h-0 flex-col">
    <div class="flex items-start gap-2 border-b border-border px-4 py-3">
      <div class="min-w-0 flex-1">
        <input
          class="w-full bg-transparent text-lg font-semibold outline-none"
          bind:value={title}
          oninput={() => (dirty = true)}
          aria-label={m.links_title()}
        />
        <p class="mt-0.5 text-xs text-fg-muted">{linkCategoryLabel(category)}</p>
      </div>
      <button
        type="button"
        onclick={toggleFavorite}
        class="rounded-md p-1.5 {detail.data.is_favorite ? 'text-accent' : 'text-fg-muted hover:text-fg'}"
        title={detail.data.is_favorite ? m.links_unfavorite() : m.links_favorite()}
        aria-pressed={detail.data.is_favorite}
      >
        <Star size={16} fill={detail.data.is_favorite ? "currentColor" : "none"} />
      </button>
      <button
        type="button"
        onclick={() => void openExternal(detail.data!.url)}
        class="rounded-md p-1.5 text-fg-muted hover:bg-surface-muted hover:text-fg"
        title={m.links_open()}
      >
        <ExternalLink size={16} />
      </button>
      <button
        type="button"
        onclick={remove}
        class="rounded-md p-1.5 text-fg-muted hover:bg-danger-soft hover:text-danger"
        title={m.links_delete()}
      >
        <Trash2 size={16} />
      </button>
    </div>

    {#if error}
      <p role="alert" class="mx-4 mt-3 rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">{error}</p>
    {/if}

    <div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-4">
      <label class="block text-xs font-medium text-fg-muted">
        {m.links_url()}
        <input
          class="{fieldClass} mt-1 font-mono text-xs"
          bind:value={url}
          oninput={() => (dirty = true)}
        />
      </label>

      <label class="block text-xs font-medium text-fg-muted">
        {m.links_description()}
        <textarea
          class="{fieldClass} mt-1 min-h-20 resize-y"
          bind:value={description}
          oninput={() => (dirty = true)}
        ></textarea>
      </label>

      <label class="block text-xs font-medium text-fg-muted">
        {m.links_category()}
        <select
          class="{fieldClass} mt-1"
          bind:value={category}
          onchange={() => (dirty = true)}
        >
          {#each categories as c (c)}
            <option value={c}>{linkCategoryLabel(c)}</option>
          {/each}
        </select>
      </label>

      {#if dirty}
        <button
          type="button"
          onclick={save}
          class="rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast"
        >
          {m.links_save()}
        </button>
      {/if}

      <TagEditor
        tags={detail.data.tags}
        suggestions={taxonomy?.tags ?? []}
        onchange={(names) => void setTags(names)}
        onselect={(tag) => onfiltertag?.(tag)}
      />

      <div class="flex flex-wrap gap-2">
        <button
          type="button"
          onclick={createNote}
          title={m.links_create_note_hint()}
          class="inline-flex items-center gap-1.5 rounded-lg border border-border px-2.5 py-1.5 text-xs hover:bg-surface-muted"
        >
          <NotebookPen size={13} />
          {m.links_create_note()}
        </button>
        <button
          type="button"
          onclick={createTask}
          title={m.links_create_task_hint()}
          class="inline-flex items-center gap-1.5 rounded-lg border border-border px-2.5 py-1.5 text-xs hover:bg-surface-muted"
        >
          <ListTodo size={13} />
          {m.links_create_task()}
        </button>
      </div>

      <LinkRelations relations={detail.data.relations} onchange={(r) => void setRelations(r)} />
    </div>
  </div>
{/if}
