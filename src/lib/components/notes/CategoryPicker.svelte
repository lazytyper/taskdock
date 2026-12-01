<script lang="ts">
  import Folder from "@lucide/svelte/icons/folder";
  import type { Category } from "../../bindings";
  import { m } from "../../i18n/index.svelte";

  interface Props {
    categories: Category[];
    value: string | null;
    onchange: (id: string | null) => void;
    oncreate: (name: string) => Promise<void>;
    disabled?: boolean;
  }

  let { categories, value, onchange, oncreate, disabled = false }: Props = $props();

  const NEW = "__new__";
  let creating = $state(false);
  let draft = $state("");
  let busy = $state(false);
  let input: HTMLInputElement | undefined = $state();

  const selected = $derived(categories.find((c) => c.id === value) ?? null);

  $effect(() => {
    if (creating) input?.focus();
  });

  function onselect(event: Event & { currentTarget: HTMLSelectElement }) {
    const next = event.currentTarget.value;
    if (next === NEW) {
      event.currentTarget.value = value ?? "";
      creating = true;
      return;
    }
    onchange(next === "" ? null : next);
  }

  async function submit() {
    const name = draft.trim();
    if (name === "" || busy) return;
    busy = true;
    try {
      await oncreate(name);
      creating = false;
      draft = "";
    } finally {
      busy = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      void submit();
    } else if (event.key === "Escape") {
      event.stopPropagation();
      creating = false;
      draft = "";
    }
  }
</script>

<div class="flex items-center gap-1.5">
  {#if selected}
    <span class="size-2.5 shrink-0 rounded-full" style:background-color={selected.color} aria-hidden="true"></span>
  {:else}
    <Folder size={14} class="shrink-0 text-fg-muted" aria-hidden="true" />
  {/if}
  {#if creating}
    <input
      bind:this={input}
      bind:value={draft}
      {onkeydown}
      onblur={() => {
        if (draft.trim() === "") creating = false;
      }}
      disabled={busy}
      maxlength={60}
      placeholder={m.notes_new_category_placeholder()}
      aria-label={m.notes_new_category()}
      class="h-7 w-40 rounded-md border border-border bg-surface px-2 text-xs outline-none focus:border-accent"
    />
  {:else}
    <select
      value={value ?? ""}
      onchange={onselect}
      {disabled}
      aria-label={m.notes_category()}
      class="h-7 max-w-44 rounded-md border border-transparent bg-transparent px-1 text-xs text-fg outline-none hover:border-border focus:border-accent"
    >
      <option value="">{m.notes_no_category()}</option>
      {#each categories as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
      <option value={NEW}>{m.notes_new_category()}</option>
    </select>
  {/if}
</div>
