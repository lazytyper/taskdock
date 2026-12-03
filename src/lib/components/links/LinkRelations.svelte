<script lang="ts">
  import Link2 from "@lucide/svelte/icons/link-2";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import NotebookPen from "@lucide/svelte/icons/notebook-pen";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import { commands, type LinkRelationRef, type LinkedItem } from "../../bindings";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { itemTypeLabel } from "../../i18n/labels";
  import { call, errorMessage } from "../../ipc/client";
  import { focus } from "../../stores/focus.svelte";

  interface Props {
    relations: LinkedItem[];
    onchange: (relations: LinkRelationRef[]) => void;
    disabled?: boolean;
  }

  let { relations, onchange, disabled = false }: Props = $props();

  let picking = $state(false);
  let query = $state("");
  let results = $state<LinkedItem[]>([]);
  let error = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();

  const key = (l: { item_type: string; item_id: string }) => `${l.item_type}:${l.item_id}`;
  const linked = $derived(new Set(relations.map(key)));
  const candidates = $derived(results.filter((r) => !linked.has(key(r))));

  $effect(() => {
    if (!picking) return;
    const q = query;
    input?.focus();
    let cancelled = false;
    const timer = setTimeout(() => {
      call(() => commands.listLinkRelationTargets(q, 20))
        .then((items) => {
          if (cancelled) return;
          results = items;
          error = null;
        })
        .catch((err: unknown) => {
          if (!cancelled) error = errorMessage(err);
        });
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });

  function refs(items: LinkedItem[]): LinkRelationRef[] {
    return items.map((i) => ({ item_type: i.item_type, item_id: i.item_id }));
  }

  function add(item: LinkedItem) {
    onchange(refs([...relations, item]));
    picking = false;
    query = "";
  }

  function remove(item: LinkedItem) {
    onchange(refs(relations.filter((r) => key(r) !== key(item))));
  }

  function icon(type: string) {
    return type === "task" ? ListTodo : NotebookPen;
  }
</script>

<div class="flex flex-col gap-2">
  <div class="flex items-center gap-1.5 text-xs font-medium text-fg-muted">
    <Link2 size={13} />
    {m.links_relations()}
  </div>

  {#if relations.length > 0}
    <ul class="flex flex-col gap-1">
      {#each relations as item (key(item))}
        {@const Icon = icon(item.item_type)}
        <li class="flex items-center gap-1.5 rounded-md bg-surface-muted px-2 py-1 text-sm">
          <Icon size={13} class="shrink-0 text-fg-muted" />
          <button
            type="button"
            class="min-w-0 flex-1 truncate text-left hover:text-accent"
            title={m.notes_open_linked({ type: itemTypeLabel(item.item_type) })}
            onclick={() => focus.open({ type: item.item_type, id: item.item_id, archived: item.is_closed })}
          >
            {item.title}
            {#if item.date}
              <span class="text-xs text-fg-muted"> · {formatDate(item.date, { dateStyle: "medium" })}</span>
            {/if}
          </button>
          <button
            type="button"
            {disabled}
            class="rounded p-0.5 text-fg-muted hover:bg-border hover:text-fg"
            aria-label={m.links_unlink({ title: item.title })}
            onclick={() => remove(item)}
          >
            <X size={12} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if picking}
    <div class="rounded-lg border border-border p-2">
      <input
        bind:this={input}
        bind:value={query}
        type="search"
        placeholder={m.links_relation_search()}
        aria-label={m.links_relation_search()}
        class="mb-1.5 h-7 w-full rounded-md border border-border bg-bg px-2 text-xs outline-none focus:border-accent"
        onkeydown={(e) => {
          if (e.key === "Escape") {
            picking = false;
            query = "";
          }
        }}
      />
      {#if error}
        <p class="px-1 text-xs text-danger">{error}</p>
      {:else if candidates.length === 0}
        <p class="px-1 py-1 text-xs text-fg-muted">{m.links_relation_none()}</p>
      {:else}
        <ul class="max-h-40 overflow-y-auto">
          {#each candidates as item (key(item))}
            {@const Icon = icon(item.item_type)}
            <li>
              <button
                type="button"
                class="flex w-full items-center gap-1.5 rounded-md px-1.5 py-1 text-left text-sm hover:bg-surface-muted"
                onclick={() => add(item)}
              >
                <Icon size={13} class="text-fg-muted" />
                <span class="truncate">{item.title}</span>
                <span class="ml-auto text-[10px] text-fg-muted">{itemTypeLabel(item.item_type)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {:else}
    <button
      type="button"
      {disabled}
      onclick={() => (picking = true)}
      class="inline-flex items-center gap-1 self-start rounded-md px-1.5 py-1 text-xs text-accent hover:bg-accent-soft disabled:opacity-40"
    >
      <Plus size={12} />
      {relations.length === 0 ? m.links_relation_add_first() : m.links_relation_add()}
    </button>
  {/if}
</div>
