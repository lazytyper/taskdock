<script lang="ts">
  import { handleGlobalShortcut } from "./shortcuts";

  function onkeydown(event: KeyboardEvent) {
    if (!event.defaultPrevented && handleGlobalShortcut(event)) event.preventDefault();
  }
</script>

<svelte:window {onkeydown} />
