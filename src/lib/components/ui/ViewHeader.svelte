<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    subtitle?: string;
    actions?: Snippet;
  }

  let { title, subtitle, actions }: Props = $props();
</script>

<header class="mb-5 flex items-end justify-between gap-4">
  <div>
    <h1 class="text-xl font-semibold">{title}</h1>
    {#if subtitle}
      <p class="mt-0.5 text-sm text-fg-muted">{subtitle}</p>
    {/if}
  </div>
  {#if actions}
    <div class="flex items-center gap-2">{@render actions()}</div>
  {/if}
</header>
