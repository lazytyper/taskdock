<script lang="ts">
  import { tick } from "svelte";
  import { continueList, indentListLines, type EditResult } from "../../markdown/editing";

  interface Props {
    value: string;
    label: string;
    placeholder?: string;
    oninput: (value: string) => void;
    onblur?: () => void;
  }

  let { value, label, placeholder, oninput, onblur }: Props = $props();
  let textarea: HTMLTextAreaElement | undefined = $state();

  export function focus(): void {
    textarea?.focus();
  }

  /**
   * Wendet eine Bearbeitung über `insertText` an, damit Rückgängig/Wiederholen
   * des Textfelds erhalten bleibt; Fallback: Wert direkt setzen.
   */
  async function apply(el: HTMLTextAreaElement, result: EditResult) {
    const old = el.value;
    const next = result.value;
    let prefix = 0;
    while (prefix < old.length && prefix < next.length && old[prefix] === next[prefix]) prefix++;
    let suffix = 0;
    while (
      suffix < old.length - prefix &&
      suffix < next.length - prefix &&
      old[old.length - 1 - suffix] === next[next.length - 1 - suffix]
    ) {
      suffix++;
    }
    el.setSelectionRange(prefix, old.length - suffix);
    const inserted = next.slice(prefix, next.length - suffix);
    // eslint-disable-next-line @typescript-eslint/no-deprecated
    const ok = inserted === "" ? document.execCommand("delete") : document.execCommand("insertText", false, inserted);
    if (!ok || el.value !== next) {
      el.value = next;
      oninput(next);
    }
    await tick();
    el.setSelectionRange(result.selectionStart, result.selectionEnd);
  }

  function onkeydown(event: KeyboardEvent) {
    const el = event.currentTarget as HTMLTextAreaElement;
    if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    let result: EditResult | null = null;
    if (event.key === "Enter" && !event.shiftKey) {
      result = continueList(el.value, el.selectionStart, el.selectionEnd);
    } else if (event.key === "Tab") {
      result = indentListLines(el.value, el.selectionStart, el.selectionEnd, event.shiftKey);
    }
    if (result) {
      event.preventDefault();
      void apply(el, result);
    }
  }
</script>

<textarea
  bind:this={textarea}
  {value}
  {placeholder}
  aria-label={label}
  spellcheck="true"
  oninput={(e) => oninput(e.currentTarget.value)}
  {onkeydown}
  {onblur}
  class="h-full min-h-48 w-full resize-none bg-transparent font-mono text-[13px] leading-relaxed text-fg outline-none placeholder:text-fg-muted"
></textarea>
