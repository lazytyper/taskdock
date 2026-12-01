<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Copy from "@lucide/svelte/icons/copy";
  import { m } from "../../../i18n/index.svelte";
  import { highlightCode } from "../../../markdown/highlight";

  let { lang, text }: { lang: string; text: string } = $props();

  const tokens = $derived(highlightCode(text, lang));
  let copied = $state(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      copied = false;
    }
  }
</script>

<div class="md-code group">
  <div class="md-code-bar">
    <span>{lang || m.notes_code()}</span>
    <button type="button" class="md-code-copy" onclick={copy} title={m.notes_copy_code()} aria-label={m.notes_copy_code()}>
      {#if copied}<Check size={13} />{:else}<Copy size={13} />{/if}
    </button>
  </div>
  <pre><code
      >{#each tokens as token, i (i)}{#if token.kind === "plain"}{token.text}{:else}<span class="tok-{token.kind}"
            >{token.text}</span
          >{/if}{/each}</code
    ></pre>
</div>
