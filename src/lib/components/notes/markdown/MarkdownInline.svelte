<script lang="ts">
  import MarkdownInline from "./MarkdownInline.svelte";
  import { m } from "../../../i18n/index.svelte";
  import { openExternal } from "../../../ipc/opener";
  import type { Inline } from "../../../markdown/types";

  let { inlines }: { inlines: Inline[] } = $props();

  function open(event: MouseEvent, href: string) {
    event.preventDefault();
    if (event.type === "auxclick" && event.button !== 1) return;
    void openExternal(href);
  }
</script>

{#each inlines as node, i (i)}{#if node.type === "text"}{node.text}{:else if node.type === "strong"}<strong
      ><MarkdownInline inlines={node.children} /></strong
    >{:else if node.type === "em"}<em><MarkdownInline inlines={node.children} /></em>{:else if node.type === "del"}<del
      ><MarkdownInline inlines={node.children} /></del
    >{:else if node.type === "code"}<code class="md-inline-code">{node.text}</code>{:else if node.type === "link"}{#if node.href}{@const href =
          node.href}<a
          {href}
          title={m.notes_open_link({ url: href })}
          rel="noopener noreferrer"
          target="_blank"
          class="md-link"
          onclick={(e) => open(e, href)}
          onauxclick={(e) => open(e, href)}><MarkdownInline inlines={node.children} /></a
        >{:else}<span class="md-link-blocked" title={m.notes_link_blocked()}><MarkdownInline inlines={node.children} /></span
        >{/if}{:else if node.type === "br"}<br />{/if}{/each}
