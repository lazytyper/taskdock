<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title?: string;
    children: Snippet;
  }

  let { title, children }: Props = $props();
</script>

<section class="rounded-xl border border-border bg-surface p-4 shadow-elevated">
  {#if title}
    <h2 class="mb-3 text-xs font-semibold tracking-wide text-fg-muted uppercase">{title}</h2>
  {/if}
  {@render children()}
</section>
