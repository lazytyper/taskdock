<script lang="ts">
  import { commands, events } from "../bindings";
  import UniversalInputBar from "../components/capture/UniversalInputBar.svelte";
  import { i18n, m } from "../i18n/index.svelte";
  import { isTauri } from "../ipc/client";
  import { captureStore } from "../stores/capture.svelte";

  let container: HTMLDivElement | undefined = $state();

  function close() {
    if (isTauri()) void commands.hideQuickCapture();
  }

  function prepare() {
    captureStore.startNew();
  }

  $effect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void events.quickCaptureOpened.listen(prepare).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  // Das Fenster kann den Fokus erst nach dem Event erhalten; dann gehört er ins Eingabefeld.
  function onWindowFocus() {
    captureStore.focus();
  }

  // Fensterhöhe folgt dem Inhalt (Vorschau-Chips wachsen und schrumpfen).
  $effect(() => {
    if (!container || !isTauri()) return;
    const observer = new ResizeObserver(() => {
      if (container) void commands.setQuickCaptureHeight(container.getBoundingClientRect().height);
    });
    observer.observe(container);
    return () => observer.disconnect();
  });
</script>

<svelte:window onfocus={onWindowFocus} />

{#key i18n.locale}
  <div bind:this={container} class="bg-bg px-3 pt-3 pb-2 text-fg" data-layout="quick-capture">
    <p class="sr-only">{m.quick_capture_title()}</p>
    <UniversalInputBar onsubmitted={close} onclose={close} />
  </div>
{/key}
