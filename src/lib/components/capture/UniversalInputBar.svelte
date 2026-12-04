<script lang="ts">
  import CornerDownLeft from "@lucide/svelte/icons/corner-down-left";
  import X from "@lucide/svelte/icons/x";
  import { commands, type DismissedToken, type ItemType, type ParsedCapturePreview } from "../../bindings";
  import { formatDay, m } from "../../i18n/index.svelte";
  import { itemTypeLabel, priorityLabel, tokenKindLabel } from "../../i18n/labels";
  import { call, errorMessage, isTauri } from "../../ipc/client";
  import { keymap } from "../../keyboard/keymap.svelte";
  import { captureStore } from "../../stores/capture.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import { toLocalIsoWithOffset } from "../../utils/dates";
  import { browserTimeZone } from "../../utils/taskInput";

  interface Props {
    /** Nach erfolgreichem Anlegen (z. B. um das Schnelleingabe-Fenster zu schließen). */
    onsubmitted?: () => void;
    /** Esc bei leerer Zeile bzw. nach dem Verwerfen. */
    onclose?: () => void;
  }

  let { onsubmitted, onclose }: Props = $props();

  let raw = $state("");
  let dismissed = $state<DismissedToken[]>([]);
  let preview = $state<ParsedCapturePreview | null>(null);
  let parseError = $state<string | null>(null);
  let submitting = $state(false);
  /** Manuelle Typwahl; `null` = Parser-Heuristik / Präfix. */
  let typeOverride = $state<ItemType | null>(null);
  let input: HTMLInputElement | undefined = $state();
  const backendAvailable = isTauri();
  let seq = 0;

  const editing = $derived(captureStore.editing);
  const typeChoices: { id: ItemType; label: () => string }[] = [
    { id: "task", label: () => m.capture_type_task() },
    { id: "event", label: () => m.capture_type_event() },
    { id: "note", label: () => m.capture_type_note() },
    { id: "link", label: () => m.capture_type_link() },
  ];
  const activeType = $derived<ItemType>(
    editing ? "task" : (typeOverride ?? preview?.item_type ?? "note"),
  );

  $effect(() => {
    const text = raw;
    const ignored = $state.snapshot(dismissed);
    const override = editing ? null : typeOverride;
    if (!backendAvailable || text.trim() === "") {
      preview = null;
      parseError = null;
      return;
    }
    const current = ++seq;
    call(() =>
      commands.parseQuickInput(text, toLocalIsoWithOffset(new Date()), ignored, override),
    )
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

  // Abwahlen, deren Text nicht mehr in der Eingabe steht, verfallen.
  $effect(() => {
    const lower = raw.toLowerCase();
    if (dismissed.some((d) => !lower.includes(d.text.toLowerCase()))) {
      dismissed = dismissed.filter((d) => lower.includes(d.text.toLowerCase()));
    }
  });

  let lastPrefill = 0;
  $effect(() => {
    const prefill = captureStore.prefill;
    if (!prefill || prefill.seq === lastPrefill) return;
    lastPrefill = prefill.seq;
    raw = prefill.text;
    dismissed = [];
    typeOverride = null;
    queueMicrotask(() => {
      input?.focus();
      input?.setSelectionRange(raw.length, raw.length);
    });
  });

  let lastFocus = 0;
  $effect(() => {
    const request = captureStore.focusRequest;
    if (request === lastFocus) return;
    lastFocus = request;
    input?.focus();
    input?.select();
  });

  function reset() {
    raw = "";
    dismissed = [];
    preview = null;
    typeOverride = null;
    captureStore.cancelEdit();
  }

  function setType(type: ItemType) {
    if (editing) return;
    typeOverride = type;
    // Präfix entfernen, damit UI-Schalter und Text nicht widersprechen.
    const stripped = raw.replace(
      /^\s*(?:t|todo|task|aufgabe|e|termin|event|cal|n|notiz|note|l|link|url|verweis):\s*/i,
      "",
    );
    if (stripped !== raw) raw = stripped;
  }

  async function submit() {
    if (raw.trim() === "" || submitting) return;
    if (!backendAvailable) {
      parseError = m.backend_unavailable();
      return;
    }
    submitting = true;
    try {
      const target = captureStore.editing;
      const created = await call(() =>
        commands.submitQuickInput({
          raw,
          now_iso: toLocalIsoWithOffset(new Date()),
          timezone: browserTimeZone(),
          dismissed: $state.snapshot(dismissed),
          target_id: target?.id ?? null,
          type_override: target ? null : typeOverride,
        }),
      );
      reset();
      const title = created.title;
      const text =
        target !== null
          ? m.capture_updated_task({ title })
          : created.item_type === "event"
            ? m.capture_created_event({ title })
            : created.item_type === "note"
              ? m.capture_created_note({ title })
              : created.item_type === "link"
                ? m.capture_created_link({ title })
                : m.capture_created_task({ title });
      tasksStore.show(text, "info", created.item_type === "task");
      onsubmitted?.();
    } catch (err) {
      parseError = errorMessage(err);
    } finally {
      submitting = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      reset();
      input?.blur();
      onclose?.();
    } else if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      void submit();
    }
  }

  function dismiss(token: DismissedToken) {
    dismissed = [...dismissed, { kind: token.kind, text: token.text }];
  }

  function restore(token: DismissedToken) {
    dismissed = dismissed.filter((d) => !(d.kind === token.kind && d.text.toLowerCase() === token.text.toLowerCase()));
  }

  function recurrenceText(frequency: string): string {
    switch (frequency) {
      case "hourly":
        return m.tasks_recurrence_hourly();
      case "daily":
        return m.tasks_recurrence_daily();
      case "weekly":
        return m.tasks_recurrence_weekly();
      case "monthly":
        return m.tasks_recurrence_monthly();
      case "yearly":
        return m.tasks_recurrence_yearly();
      default:
        return frequency;
    }
  }

  const details = $derived.by(() => {
    if (!preview) return [] as string[];
    const parts: string[] = [];
    const noteOrLink = preview.item_type === "note" || preview.item_type === "link";
    if (preview.url) parts.push(preview.url);
    if (!noteOrLink && preview.date) {
      parts.push(formatDay(preview.date, { weekday: "short", day: "numeric", month: "short", year: "numeric" }));
    }
    if (!noteOrLink && preview.start_time) {
      parts.push(preview.end_time ? `${preview.start_time}–${preview.end_time}` : preview.start_time);
    }
    if (!noteOrLink && preview.recurrence) {
      parts.push(`${m.capture_recurrence()}: ${recurrenceText(preview.recurrence.frequency)}`);
    }
    if (!noteOrLink && preview.priority) parts.push(`${m.token_priority()}: ${priorityLabel(preview.priority)}`);
    if (preview.category) parts.push(`@${preview.category}`);
    for (const tag of preview.tags) parts.push(`#${tag}`);
    if (!noteOrLink && preview.reminder_minutes_before) {
      parts.push(m.reminder_minutes_before({ minutes: preview.reminder_minutes_before }));
    }
    return parts;
  });
</script>

<div class="relative">
  {#if editing}
    <div class="mb-1.5 flex items-center gap-2 px-1 text-xs text-accent">
      <span class="font-medium">{m.capture_edit_mode({ title: editing.title })}</span>
      <button
        type="button"
        onclick={reset}
        class="inline-flex items-center rounded p-0.5 hover:bg-accent-soft"
        title={m.capture_edit_cancel()}
        aria-label={m.capture_edit_cancel()}
      >
        <X size={12} />
      </button>
    </div>
  {:else}
    <div
      role="group"
      aria-label={m.capture_type_label()}
      class="mb-1.5 flex w-fit rounded-lg border border-border bg-surface p-0.5"
    >
      {#each typeChoices as choice (choice.id)}
        <button
          type="button"
          aria-pressed={activeType === choice.id}
          onclick={() => setType(choice.id)}
          class="rounded-md px-2.5 py-1 text-xs font-medium {activeType === choice.id
            ? 'bg-accent-soft text-accent'
            : 'text-fg-muted hover:text-fg'}"
        >
          {choice.label()}
        </button>
      {/each}
    </div>
  {/if}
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
    {#if keymap.label("focus_capture")}
    <kbd class="hidden rounded border border-border px-1.5 py-0.5 text-[11px] text-fg-muted md:inline">
      {keymap.label("focus_capture")}
    </kbd>
    {/if}
    <button
      type="button"
      disabled={raw.trim() === "" || submitting}
      onclick={submit}
      title={m.capture_save_hint()}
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
      {#if preview.tokens.length > 0 || dismissed.length > 0}
        <ul class="mt-1 flex flex-wrap gap-1" aria-label={m.capture_label()}>
          {#each preview.tokens as token (`${token.start}-${token.end}`)}
            <li>
              <button
                type="button"
                onclick={() => dismiss(token)}
                class="rounded-full border border-border px-2 py-0.5 text-fg-muted hover:border-danger"
                title={m.capture_chip_dismiss({ text: token.text })}
              >
                <span class="text-[10px] uppercase">{tokenKindLabel(token.kind)}</span>
                <span class="ml-1 font-mono text-fg">{token.text}</span>
              </button>
            </li>
          {/each}
          {#each dismissed as token (`${token.kind}-${token.text}`)}
            <li>
              <button
                type="button"
                onclick={() => restore(token)}
                class="rounded-full border border-dashed border-border px-2 py-0.5 text-fg-muted line-through opacity-70 hover:opacity-100"
                title={m.capture_chip_restore({ text: token.text })}
              >
                <span class="text-[10px] uppercase">{tokenKindLabel(token.kind)}</span>
                <span class="ml-1 font-mono">{token.text}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
    {#if raw.trim() !== ""}
      <p class="mt-1 text-fg-muted">{m.capture_save_hint()}</p>
    {/if}
  </div>
</div>
