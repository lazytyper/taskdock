<script lang="ts">
  import "./markdown.css";
  import MarkdownBlocks from "./MarkdownBlocks.svelte";
  import { parseMarkdown } from "../../../markdown/parse";

  interface Props {
    source: string;
    ontoggle?: (line: number, checked: boolean) => void;
    empty?: string;
  }

  let { source, ontoggle, empty }: Props = $props();

  const blocks = $derived(parseMarkdown(source));
</script>

<div class="md-preview">
  {#if blocks.length === 0 && empty}
    <p class="md-empty">{empty}</p>
  {:else}
    <MarkdownBlocks {blocks} {ontoggle} />
  {/if}
</div>
