<script lang="ts">
  import Clock from "@lucide/svelte/icons/clock";
  import Link2 from "@lucide/svelte/icons/link-2";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import { commands, type LinkedItem, type NoteLinkRef } from "../../bindings";
  import { formatDate, formatDay, m } from "../../i18n/index.svelte";
  import { itemTypeLabel } from "../../i18n/labels";
  import { call, errorMessage } from "../../ipc/client";
  import { focus } from "../../stores/focus.svelte";

  interface Props {
    links: LinkedItem[];
    onchange: (links: NoteLinkRef[]) => void;
    disabled?: boolean;
  }

  let { links, onchange, disabled = false }: Props = $props();

  let picking = $state(false);
  let query = $state("");
  let results = $state<LinkedItem[]>([]);
  let error = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();

  const key = (l: { item_type: string; item_id: string }) => `${l.item_type}:${l.item_id}`;
  const linked = $derived(new Set(links.map(key)));
  const candidates = $derived(results.filter((r) => !linked.has(key(r))));

  $effect(() => {
    if (!picking) return;
    const q = query;
    input?.focus();
    let cancelled = false;
    const timer = setTimeout(() => {
      call(() => commands.listLinkTargets(q, 20))
        .then((items) => {
          if (cancelled) return;
          results = items;
          error = null;
        })
        .catch((err: unknown) => {
          if (!cancelled) error = errorMessage(err);
        });
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });

  function refs(items: LinkedItem[]): NoteLinkRef[] {
    return items.map((l) => ({ item_type: l.item_type, item_id: l.item_id }));
  }

  function add(item: LinkedItem) {
    onchange([...refs(links), { item_type: item.item_type, item_id: item.item_id }]);
    picking = false;
    query = "";
  }

  function remove(item: LinkedItem) {
    onchange(refs(links.filter((l) => key(l) !== key(item))));
  }

  function dateLabel(item: LinkedItem): string | null {
    if (!item.date) return null;
    if (/^\d{4}-\d{2}-\d{2}$/.test(item.date)) return formatDay(item.date);
    return formatDate(item.date, { dateStyle: "medium", timeStyle: "short" });
  }
</script>

{#snippet itemLabel(item: LinkedItem)}
  {#if item.item_type === "task"}<ListTodo size={13} class="shrink-0" />{:else}<Clock size={13} class="shrink-0" />{/if}
  <span class="sr-only">{itemTypeLabel(item.item_type)}:</span>
  <span class="truncate {item.is_closed ? 'text-fg-muted line-through' : ''}">{item.title}</span>
  {#if dateLabel(item)}<span class="shrink-0 text-fg-muted">· {dateLabel(item)}</span>{/if}
{/snippet}

<div class="flex min-w-0 flex-wrap items-center gap-1 text-xs">
  <Link2 size={14} class="shrink-0 text-fg-muted" aria-hidden="true" />
  {#each links as item (key(item))}
    <span class="inline-flex max-w-72 items-center gap-1 rounded-md border border-border py-0.5 pr-0.5 pl-1.5">
      <button
        type="button"
        class="flex min-w-0 items-center gap-1 hover:text-accent"
        title={m.notes_open_linked({ type: itemTypeLabel(item.item_type) })}
        onclick={() => focus.open({ type: item.item_type, id: item.item_id, archived: item.is_closed })}
      >
        {@render itemLabel(item)}
      </button>
      <button
        type="button"
        {disabled}
        class="rounded p-0.5 text-fg-muted hover:bg-surface-muted hover:text-fg"
        aria-label={m.notes_unlink({ title: item.title })}
        onclick={() => remove(item)}
      >
        <X size={11} />
      </button>
    </span>
  {/each}

  <div class="relative">
    <button
      type="button"
      {disabled}
      onclick={() => (picking = !picking)}
      aria-expanded={picking}
      class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-fg-muted hover:bg-surface-muted hover:text-fg"
    >
      <Plus size={12} />
      {links.length === 0 ? m.notes_link_add_first() : m.notes_link_add()}
    </button>
    {#if picking}
      <div
        role="dialog"
        aria-label={m.notes_link_add()}
        tabindex="-1"
        class="absolute top-full left-0 z-20 mt-1 w-80 rounded-lg border border-border bg-surface p-2 shadow-elevated"
        onkeydown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            picking = false;
          }
        }}
      >
        <input
          bind:this={input}
          bind:value={query}
          placeholder={m.notes_link_search()}
          aria-label={m.notes_link_search()}
          class="mb-1 h-8 w-full rounded-md border border-border bg-surface px-2 outline-none focus:border-accent"
        />
        {#if error}
          <p role="alert" class="px-1 py-1 text-danger">{error}</p>
        {:else if candidates.length === 0}
          <p class="px-1 py-1 text-fg-muted">{m.notes_link_none()}</p>
        {:else}
          <ul class="max-h-64 overflow-y-auto">
            {#each candidates as item (key(item))}
              <li>
                <button
                  type="button"
                  onclick={() => add(item)}
                  class="flex w-full min-w-0 items-center gap-1.5 rounded px-1.5 py-1 text-left hover:bg-surface-muted focus:bg-surface-muted"
                >
                  {@render itemLabel(item)}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
  </div>
</div>
