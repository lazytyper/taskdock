<script lang="ts">
  import CodeBlock from "./CodeBlock.svelte";
  import MarkdownBlocks from "./MarkdownBlocks.svelte";
  import MarkdownInline from "./MarkdownInline.svelte";
  import { m } from "../../../i18n/index.svelte";
  import { blocksText } from "../../../markdown/text";
  import type { Block } from "../../../markdown/types";

  interface Props {
    blocks: Block[];
    /** Ohne Handler sind Checklisten schreibgeschützt. */
    ontoggle?: (line: number, checked: boolean) => void;
  }

  let { blocks, ontoggle }: Props = $props();
</script>

{#each blocks as block, i (i)}
  {#if block.type === "heading"}
    <svelte:element this={`h${block.level}`} class="md-h md-h{block.level}"
      ><MarkdownInline inlines={block.children} /></svelte:element
    >
  {:else if block.type === "paragraph"}
    <p><MarkdownInline inlines={block.children} /></p>
  {:else if block.type === "code"}
    <CodeBlock lang={block.lang} text={block.text} />
  {:else if block.type === "quote"}
    <blockquote><MarkdownBlocks blocks={block.children} {ontoggle} /></blockquote>
  {:else if block.type === "hr"}
    <hr />
  {:else if block.type === "list"}
    {#snippet items()}
      {#each block.items as item (item.line)}
        <li class={item.checked === null ? undefined : "md-task"}>
          {#if item.checked !== null}
            <input
              type="checkbox"
              checked={item.checked}
              disabled={!ontoggle}
              aria-label={m.notes_toggle_task({ task: blocksText(item.children) || "–" })}
              onchange={(e) => ontoggle?.(item.line, e.currentTarget.checked)}
            />
          {/if}
          <div class={item.checked ? "md-task-done" : undefined}>
            <MarkdownBlocks blocks={item.children} {ontoggle} />
          </div>
        </li>
      {/each}
    {/snippet}
    {#if block.ordered}
      <ol start={block.start}>{@render items()}</ol>
    {:else}
      <ul class={block.items.every((item) => item.checked !== null) ? "md-tasklist" : undefined}>{@render items()}</ul>
    {/if}
  {/if}
{/each}
