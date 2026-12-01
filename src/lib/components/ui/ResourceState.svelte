<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { m } from "../../i18n/index.svelte";
  import type { Resource } from "../../stores/resource.svelte";

  interface Props {
    resource: Resource<T[]>;
    empty: string;
    children: Snippet<[T[]]>;
  }

  let { resource, empty, children }: Props = $props();
</script>

{#if !resource.backendAvailable}
  <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
{:else if resource.error}
  <p role="alert" class="rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
    {m.error_generic({ message: resource.error })}
  </p>
{:else if resource.data === null}
  <p class="text-sm text-fg-muted">{m.loading()}</p>
{:else if resource.data.length === 0}
  <p class="text-sm text-fg-muted">{empty}</p>
{:else}
  {@render children(resource.data)}
{/if}
