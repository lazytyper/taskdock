<script lang="ts">
  import Hash from "@lucide/svelte/icons/hash";
  import X from "@lucide/svelte/icons/x";
  import type { Tag, TagRef } from "../../bindings";
  import { m } from "../../i18n/index.svelte";
  import { normalizeTag } from "../../utils/tags";

  interface Props {
    tags: TagRef[];
    suggestions: Tag[];
    onchange: (names: string[]) => void;
    onselect?: (tag: TagRef) => void;
    disabled?: boolean;
  }

  let { tags, suggestions, onchange, onselect, disabled = false }: Props = $props();

  let draft = $state("");
  let error = $state<string | null>(null);
  const listId = `tag-suggestions-${Math.random().toString(36).slice(2, 9)}`;

  const assigned = $derived(new Set(tags.map((t) => t.name.toLowerCase())));
  const available = $derived(suggestions.filter((s) => !assigned.has(s.name.toLowerCase())));

  function commit() {
    if (draft.trim() === "") return;
    const name = normalizeTag(draft);
    if (name === null) {
      error = m.notes_tag_invalid();
      return;
    }
    error = null;
    draft = "";
    if (assigned.has(name.toLowerCase())) return;
    onchange([...tags.map((t) => t.name), name]);
  }

  function remove(tag: TagRef) {
    onchange(tags.filter((t) => t.id !== tag.id).map((t) => t.name));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter" || event.key === "," || (event.key === " " && draft.trim() !== "")) {
      event.preventDefault();
      commit();
    } else if (event.key === "Backspace" && draft === "" && tags.length > 0) {
      remove(tags[tags.length - 1]!);
    } else if (event.key === "Escape") {
      draft = "";
      error = null;
    }
  }
</script>

<div class="flex min-w-0 flex-wrap items-center gap-1">
  <Hash size={14} class="shrink-0 text-fg-muted" aria-hidden="true" />
  {#each tags as tag (tag.id)}
    <span class="inline-flex items-center gap-0.5 rounded-full bg-surface-muted py-0.5 pr-1 pl-2 text-xs">
      <button
        type="button"
        class="hover:text-accent"
        title={m.notes_filter_by_tag({ tag: tag.name })}
        onclick={() => onselect?.(tag)}>#{tag.name}</button
      >
      <button
        type="button"
        {disabled}
        class="rounded-full p-0.5 text-fg-muted hover:bg-border hover:text-fg"
        aria-label={m.notes_remove_tag({ tag: tag.name })}
        onclick={() => remove(tag)}
      >
        <X size={11} />
      </button>
    </span>
  {/each}
  <input
    type="text"
    list={listId}
    bind:value={draft}
    {onkeydown}
    onblur={commit}
    {disabled}
    placeholder={m.notes_add_tag()}
    aria-label={m.notes_add_tag()}
    aria-invalid={error !== null}
    class="h-6 w-28 min-w-0 rounded-md bg-transparent px-1 text-xs outline-none placeholder:text-fg-muted focus:bg-surface-muted"
  />
  <datalist id={listId}>
    {#each available as s (s.id)}<option value={s.name}></option>{/each}
  </datalist>
  {#if error}<span role="alert" class="text-xs text-danger">{error}</span>{/if}
</div>
