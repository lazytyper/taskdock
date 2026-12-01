<script lang="ts">
  import CornerDownLeft from "@lucide/svelte/icons/corner-down-left";
  import { commands, type ParsedCapturePreview } from "../../bindings";
  import { formatDay, m } from "../../i18n/index.svelte";
  import { itemTypeLabel, priorityLabel, tokenKindLabel } from "../../i18n/labels";
  import { call, errorMessage, isTauri } from "../../ipc/client";
  import { toLocalIsoWithOffset } from "../../utils/dates";

  let raw = $state("");
  let preview = $state<ParsedCapturePreview | null>(null);
  let parseError = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();
  const backendAvailable = isTauri();
  let seq = 0;

  $effect(() => {
    const text = raw;
    notice = null;
    if (!backendAvailable || text.trim() === "") {
      preview = null;
      parseError = null;
      return;
    }
    const current = ++seq;
    call(() => commands.parseQuickInput(text, toLocalIsoWithOffset(new Date())))
      .then((result) => {
        if (current !== seq) return;
        preview = result;
        parseError = null;
      })
      .catch((err: unknown) => {
        if (current !== seq) return;
        parseError = errorMessage(err);
      });
  });

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      raw = "";
    } else if (event.key === "Enter" && raw.trim() !== "") {
      event.preventDefault();
      notice = m.capture_submit_pending();
    }
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      input?.focus();
      input?.select();
    }
  }

  const details = $derived.by(() => {
    if (!preview) return [] as string[];
    const parts: string[] = [];
    if (preview.date) parts.push(formatDay(preview.date, { weekday: "short", day: "numeric", month: "short", year: "numeric" }));
    if (preview.start_time) parts.push(preview.end_time ? `${preview.start_time}–${preview.end_time}` : preview.start_time);
    if (preview.priority) parts.push(`${m.token_priority()}: ${priorityLabel(preview.priority)}`);
    if (preview.category) parts.push(`@${preview.category}`);
    for (const tag of preview.tags) parts.push(`#${tag}`);
    if (preview.reminder_minutes_before) parts.push(m.reminder_minutes_before({ minutes: preview.reminder_minutes_before }));
    return parts;
  });
</script>

<svelte:window onkeydown={onWindowKeydown} />

<div class="relative">
  <label class="sr-only" for="universal-input">{m.capture_label()}</label>
  <div
    class="flex items-center gap-2 rounded-xl border border-border bg-surface px-3 shadow-elevated focus-within:border-accent"
  >
    <input
      id="universal-input"
      bind:this={input}
      bind:value={raw}
      onkeydown={onKeydown}
      type="text"
      autocomplete="off"
      spellcheck="false"
      placeholder={m.capture_placeholder()}
      aria-describedby="capture-preview"
      class="h-11 min-w-0 flex-1 bg-transparent text-[15px] text-fg outline-none placeholder:text-fg-muted"
    />
    <kbd class="hidden rounded border border-border px-1.5 py-0.5 text-[11px] text-fg-muted md:inline">
      {m.capture_shortcut_hint()}
    </kbd>
    <button
      type="button"
      disabled
      title={m.capture_submit_pending()}
      class="inline-flex items-center gap-1 rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast disabled:opacity-40"
    >
      <CornerDownLeft size={14} />
      {m.capture_submit()}
    </button>
  </div>

  <div id="capture-preview" aria-live="polite" class="min-h-6 px-1 pt-1.5 text-xs">
    {#if parseError}
      <span class="text-danger">{m.capture_parse_error({ message: parseError })}</span>
    {:else if !backendAvailable && raw.trim() !== ""}
      <span class="text-fg-muted">{m.backend_unavailable()}</span>
    {:else if preview}
      <div class="flex flex-wrap items-center gap-1.5">
        <span class="rounded-md bg-accent-soft px-1.5 py-0.5 font-medium text-accent">
          {m.capture_preview_type()}: {itemTypeLabel(preview.item_type)}
        </span>
        <span class="font-medium text-fg">
          {preview.title || m.capture_empty_title()}
        </span>
        {#each details as part (part)}
          <span class="rounded-md bg-surface-muted px-1.5 py-0.5 text-fg-muted">{part}</span>
        {/each}
      </div>
      {#if preview.tokens.length > 0}
        <ul class="mt-1 flex flex-wrap gap-1" aria-label={m.capture_label()}>
          {#each preview.tokens as token (`${token.start}-${token.end}`)}
            <li class="rounded-full border border-border px-2 py-0.5 text-fg-muted" title={tokenKindLabel(token.kind)}>
              <span class="text-[10px] uppercase">{tokenKindLabel(token.kind)}</span>
              <span class="ml-1 font-mono text-fg">{token.text}</span>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
    {#if notice}
      <p class="mt-1 text-fg-muted">{notice}</p>
    {/if}
  </div>
</div>
