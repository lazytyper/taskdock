<script lang="ts">
  import Link2 from "@lucide/svelte/icons/link-2";
  import Pin from "@lucide/svelte/icons/pin";
  import Star from "@lucide/svelte/icons/star";
  import type { Category, NoteSummary } from "../../bindings";
  import { formatDate, m } from "../../i18n/index.svelte";

  interface Props {
    note: NoteSummary;
    category: Category | null;
    selected: boolean;
    onselect: () => void;
    onkeydown?: (event: KeyboardEvent) => void;
  }

  let { note, category, selected, onselect, onkeydown }: Props = $props();
</script>

<li>
  <button
    type="button"
    data-note-id={note.id}
    aria-current={selected ? "true" : undefined}
    onclick={onselect}
    {onkeydown}
    class="block w-full rounded-lg px-3 py-2 text-left transition-colors {selected
      ? 'bg-accent-soft'
      : 'hover:bg-surface-muted'}"
  >
    <span class="flex items-center gap-1.5">
      {#if note.pinned}<Pin size={12} class="shrink-0 text-accent" aria-label={m.notes_pinned()} />{/if}
      {#if note.is_favorite}
        <Star size={12} class="shrink-0 fill-amber-400 text-amber-500" aria-label={m.notes_favorite_label()} />
      {/if}
      <span class="truncate font-medium {selected ? 'text-accent' : ''}">{note.title}</span>
    </span>
    {#if note.preview}
      <span class="mt-0.5 line-clamp-2 text-xs text-fg-muted">{note.preview}</span>
    {/if}
    <span class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-fg-muted">
      <time datetime={note.updated_at}>{formatDate(note.updated_at, { dateStyle: "medium" })}</time>
      {#if category}
        <span class="inline-flex items-center gap-1">
          <span class="size-2 rounded-full" style:background-color={category.color} aria-hidden="true"></span>
          {category.name}
        </span>
      {/if}
      {#each note.tag_names.slice(0, 3) as tag (tag)}<span>#{tag}</span>{/each}
      {#if note.tag_names.length > 3}<span>+{note.tag_names.length - 3}</span>{/if}
      {#if note.link_count > 0}
        <span class="inline-flex items-center gap-0.5" title={m.notes_link_count({ count: note.link_count })}>
          <Link2 size={11} />{note.link_count}
        </span>
      {/if}
    </span>
  </button>
</li>
