<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Repeat from "@lucide/svelte/icons/repeat";
  import X from "@lucide/svelte/icons/x";
  import { commands, type EventScope, type TaxonomyBundle, type TagRef } from "../../bindings";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { call, errorMessage } from "../../ipc/client";
  import { Resource } from "../../stores/resource.svelte";
  import CategoryPicker from "../notes/CategoryPicker.svelte";
  import TagEditor from "../notes/TagEditor.svelte";
  import { calendar, isSeriesMember, type EditorState } from "../../stores/calendar.svelte";
  import { addDays } from "../../utils/dates";
  import { EVENT_COLORS, REMINDER_PRESETS, formToInput, toggleAllDay, type EventForm, type FormProblem } from "../../utils/event-form";
  import { WEEKDAY_CODES, type RecurrenceFreq } from "../../utils/rrule-form";
  import { reminderLabel } from "./labels";

  let { editor }: { editor: EditorState } = $props();

  // Der Editor wird pro Öffnen neu eingehängt (`{#key editor.key}`), daher genügt der Startwert.
  // svelte-ignore state_referenced_locally
  let form = $state<EventForm>(structuredClone($state.snapshot(editor.form)));
  // svelte-ignore state_referenced_locally
  const event = editor.event;
  let recurrenceDirty = $state(false);
  let problem = $state<FormProblem | null>(null);
  let saving = $state(false);
  let scopeStep = $state<"save" | "delete" | null>(null);
  let height = $state(0);
  let taxonomyError = $state<string | null>(null);

  const taxonomy = new Resource<TaxonomyBundle>(() => call(() => commands.listTaxonomy()), ["taxonomy"]);
  $effect(() => taxonomy.start());
  const tagRefs = $derived<TagRef[]>(form.tags.map((name) => ({ id: name, name, color: null })));

  const WIDTH = 344;
  const series = $derived(event !== null && isSeriesMember(event));
  const canRepeat = $derived(!event?.is_exception);
  const left = $derived.by(() => {
    const { anchor } = editor;
    const right = anchor.right + 8;
    if (right + WIDTH <= window.innerWidth - 8) return right;
    const before = anchor.left - WIDTH - 8;
    return before >= 8 ? before : Math.max(8, (window.innerWidth - WIDTH) / 2);
  });
  const top = $derived(Math.max(8, Math.min(editor.anchor.top, window.innerHeight - height - 8)));

  const reminderOptions = $derived(
    form.reminder !== null && !(REMINDER_PRESETS as readonly number[]).includes(form.reminder)
      ? [...REMINDER_PRESETS, form.reminder].sort((a, b) => a - b)
      : [...REMINDER_PRESETS],
  );
  const freqOptions: { value: RecurrenceFreq; label: () => string }[] = [
    { value: "none", label: m.cal_repeat_none },
    { value: "hourly", label: m.cal_repeat_hourly },
    { value: "daily", label: m.cal_repeat_daily },
    { value: "weekly", label: m.cal_repeat_weekly },
    { value: "monthly", label: m.cal_repeat_monthly },
    { value: "yearly", label: m.cal_repeat_yearly },
  ];
  const unitLabel = $derived(
    {
      none: "",
      custom: "",
      hourly: m.cal_repeat_unit_hourly(),
      daily: m.cal_repeat_unit_daily(),
      weekly: m.cal_repeat_unit_weekly(),
      monthly: m.cal_repeat_unit_monthly(),
      yearly: m.cal_repeat_unit_yearly(),
    }[form.recurrence.freq],
  );
  const mondayBase = new Date(2026, 0, 5);
  const weekdayNames = WEEKDAY_CODES.map((code, i) => ({ code, label: formatDate(addDays(mondayBase, i), { weekday: "short" }) }));
  const problemText = $derived(
    problem === null
      ? ""
      : { title: m.cal_problem_title, start: m.cal_problem_start, end: m.cal_problem_end, order: m.cal_problem_order }[problem](),
  );

  function focusTitle(node: HTMLInputElement) {
    node.focus();
    node.select();
  }

  async function createCategory(name: string): Promise<void> {
    taxonomyError = null;
    try {
      form.categoryId = (await call(() => commands.upsertCategory({ id: null, name, color: null }))).id;
    } catch (err) {
      const existing = taxonomy.data?.categories.find((c) => c.name.toLowerCase() === name.trim().toLowerCase());
      if (existing) form.categoryId = existing.id;
      else taxonomyError = errorMessage(err);
    }
  }

  function markRecurrence() {
    recurrenceDirty = true;
  }

  async function save(scope: EventScope) {
    const result = formToInput(form, {
      timezone: calendar.timeZoneFor(event),
      status: event?.status,
      recurrenceDirty,
    });
    if (!result.ok) {
      problem = result.problem;
      scopeStep = null;
      return;
    }
    saving = true;
    const ok = await calendar.guard(() =>
      editor.mode === "create" || !event ? calendar.create(result.input) : calendar.update(event, result.input, scope),
    );
    saving = false;
    if (ok) calendar.closeEditor();
  }

  async function remove(scope: EventScope) {
    if (!event) return;
    saving = true;
    const ok = await calendar.guard(() => calendar.remove(event, scope));
    saving = false;
    if (ok) calendar.closeEditor();
  }

  function submit() {
    problem = null;
    if (editor.mode === "edit" && series) scopeStep = "save";
    else void save("all");
  }

  function askDelete() {
    if (series) scopeStep = "delete";
    else void remove("all");
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      if (scopeStep) scopeStep = null;
      else calendar.closeEditor();
    } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey || (e.target as HTMLElement).dataset.submit !== undefined)) {
      e.preventDefault();
      submit();
    }
  }

  function onWindowPointerDown(e: PointerEvent) {
    const target = e.target as Element | null;
    if (target && !target.closest("[data-event-editor]")) calendar.closeEditor();
  }

  const field = "rounded-md border border-border bg-surface px-2 py-1 text-sm";
  const label = "mb-1 block text-xs font-medium text-fg-muted";
</script>

<svelte:window onpointerdown={onWindowPointerDown} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  data-event-editor
  role="dialog"
  aria-label={editor.mode === "create" ? m.cal_new_event() : form.title}
  tabindex="-1"
  class="fixed z-50 flex max-h-[calc(100vh-16px)] flex-col gap-3 overflow-y-auto rounded-xl border border-border bg-surface p-4 shadow-elevated"
  style="left: {left}px; top: {top}px; width: {WIDTH}px"
  bind:clientHeight={height}
  onkeydown={onKeydown}
>
  <div class="flex items-start gap-2">
    <input
      use:focusTitle
      data-submit
      class="min-w-0 flex-1 border-b border-border bg-transparent pb-1 text-base font-semibold outline-none focus:border-accent"
      placeholder={m.cal_title_placeholder()}
      aria-label={m.cal_title_placeholder()}
      bind:value={form.title}
    />
    <button type="button" class="rounded-md p-1 text-fg-muted hover:bg-surface-muted" aria-label={m.cal_close()} onclick={() => calendar.closeEditor()}>
      <X size={16} />
    </button>
  </div>

  {#if event && series}
    <p class="-mt-1 flex items-center gap-1.5 text-xs text-fg-muted">
      <Repeat size={12} />
      {event.is_exception ? m.cal_series_exception() : m.cal_series_instance()}
    </p>
  {/if}

  <label class="flex items-center gap-2 text-sm">
    <input type="checkbox" checked={form.allDay} onchange={(e) => (form = toggleAllDay(form, e.currentTarget.checked))} />
    {m.cal_all_day()}
  </label>

  <div class="grid grid-cols-[1fr_auto] items-end gap-x-2 gap-y-2">
    <div>
      <label class={label} for="ev-start-date">{m.cal_field_start()}</label>
      <input id="ev-start-date" type="date" class="{field} w-full" bind:value={form.startDate} data-submit />
    </div>
    <input type="time" aria-label={m.cal_field_start()} class={field} bind:value={form.startTime} disabled={form.allDay} data-submit />
    <div>
      <label class={label} for="ev-end-date">{m.cal_field_end()}</label>
      <input id="ev-end-date" type="date" class="{field} w-full" bind:value={form.endDate} data-submit />
    </div>
    <input type="time" aria-label={m.cal_field_end()} class={field} bind:value={form.endTime} disabled={form.allDay} data-submit />
  </div>

  <div>
    <label class={label} for="ev-location">{m.cal_field_location()}</label>
    <input id="ev-location" class="{field} w-full" bind:value={form.location} data-submit />
  </div>

  <div class="grid grid-cols-2 gap-2">
    <div>
      <label class={label} for="ev-reminder">{m.cal_field_reminder()}</label>
      <select
        id="ev-reminder"
        class="{field} w-full"
        value={form.reminder === null ? "" : String(form.reminder)}
        onchange={(e) => (form.reminder = e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}
      >
        <option value="">{m.cal_reminder_none()}</option>
        {#each reminderOptions as minutes (minutes)}
          <option value={String(minutes)}>{reminderLabel(minutes)}</option>
        {/each}
      </select>
    </div>
    {#if canRepeat}
      <div>
        <label class={label} for="ev-repeat">{m.cal_field_repeat()}</label>
        {#if form.recurrence.freq === "custom"}
          <select
            id="ev-repeat"
            class="{field} w-full"
            value="custom"
            onchange={(e) => {
              form.recurrence = { ...form.recurrence, freq: e.currentTarget.value as RecurrenceFreq };
              markRecurrence();
            }}
          >
            <option value="custom">{m.cal_repeat_custom({ rule: form.recurrence.custom ?? "" })}</option>
            {#each freqOptions as o (o.value)}<option value={o.value}>{o.label()}</option>{/each}
          </select>
        {:else}
          <select
            id="ev-repeat"
            class="{field} w-full"
            value={form.recurrence.freq}
            onchange={(e) => {
              form.recurrence.freq = e.currentTarget.value as RecurrenceFreq;
              markRecurrence();
            }}
          >
            {#each freqOptions as o (o.value)}<option value={o.value}>{o.label()}</option>{/each}
          </select>
        {/if}
      </div>
    {/if}
  </div>

  {#if canRepeat && form.recurrence.freq !== "none" && form.recurrence.freq !== "custom"}
    <div class="flex flex-col gap-2 rounded-lg bg-surface-muted p-2.5 text-sm">
      <div class="flex items-center gap-2">
        <span>{m.cal_repeat_every()}</span>
        <input
          type="number"
          min="1"
          max="999"
          aria-label={m.cal_repeat_every()}
          class="{field} w-16"
          bind:value={form.recurrence.interval}
          oninput={markRecurrence}
          data-submit
        />
        <span>{unitLabel}</span>
      </div>
      {#if form.recurrence.freq === "weekly"}
        <div class="flex flex-wrap gap-1" role="group" aria-label={m.cal_repeat_unit_weekly()}>
          {#each weekdayNames as day (day.code)}
            {@const on = form.recurrence.weekdays.includes(day.code)}
            <button
              type="button"
              aria-pressed={on}
              class="rounded-md border px-2 py-0.5 text-xs {on ? 'border-accent bg-accent text-accent-contrast' : 'border-border bg-surface hover:bg-surface-muted'}"
              onclick={() => {
                form.recurrence.weekdays = on
                  ? form.recurrence.weekdays.filter((c) => c !== day.code)
                  : [...form.recurrence.weekdays, day.code];
                markRecurrence();
              }}
            >
              {day.label}
            </button>
          {/each}
        </div>
      {/if}
      <div class="flex items-center gap-2">
        <label for="ev-ends">{m.cal_repeat_ends()}</label>
        <select
          id="ev-ends"
          class="{field} flex-1"
          bind:value={form.recurrence.ends}
          onchange={markRecurrence}
        >
          <option value="never">{m.cal_repeat_ends_never()}</option>
          <option value="count">{m.cal_repeat_ends_count()}</option>
          <option value="until">{m.cal_repeat_ends_until()}</option>
        </select>
        {#if form.recurrence.ends === "count"}
          <input type="number" min="1" max="9999" class="{field} w-20" aria-label={m.cal_repeat_count_label()} bind:value={form.recurrence.count} oninput={markRecurrence} data-submit />
        {:else if form.recurrence.ends === "until"}
          <input type="date" class={field} aria-label={m.cal_repeat_until_label()} bind:value={form.recurrence.until} oninput={markRecurrence} data-submit />
        {/if}
      </div>
    </div>
  {/if}

  <div>
    <span class={label}>{m.cal_field_color()}</span>
    <div class="flex flex-wrap gap-1.5" role="group" aria-label={m.cal_field_color()}>
      <button
        type="button"
        title={m.cal_color_default()}
        aria-label={m.cal_color_default()}
        aria-pressed={form.color === null}
        class="size-5 rounded-full border-2 bg-surface-muted {form.color === null ? 'border-fg' : 'border-dashed border-fg-muted'}"
        onclick={() => (form.color = null)}
      ></button>
      {#each EVENT_COLORS as color (color)}
        <button
          type="button"
          aria-label={color}
          aria-pressed={form.color === color}
          class="size-5 rounded-full border-2 {form.color === color ? 'border-fg' : 'border-transparent'}"
          style="background: {color}"
          onclick={() => (form.color = color)}
        ></button>
      {/each}
    </div>
  </div>

  <div class="flex flex-col gap-1.5">
    <span class={label}>{m.notes_category()}</span>
    <CategoryPicker
      categories={taxonomy.data?.categories ?? []}
      value={form.categoryId}
      onchange={(id) => (form.categoryId = id)}
      oncreate={createCategory}
    />
    <TagEditor tags={tagRefs} suggestions={taxonomy.data?.tags ?? []} onchange={(names) => (form.tags = names)} />
    {#if taxonomyError}
      <p class="text-xs text-danger" role="alert">{taxonomyError}</p>
    {/if}
  </div>

  <div>
    <label class={label} for="ev-description">{m.cal_field_description()}</label>
    <textarea id="ev-description" rows="3" class="{field} w-full resize-y" bind:value={form.description}></textarea>
  </div>

  {#if problemText}
    <p class="text-sm text-danger" role="alert">{problemText}</p>
  {/if}

  {#if scopeStep}
    <div class="flex flex-col gap-1.5 rounded-lg bg-surface-muted p-2.5" role="group" aria-label={scopeStep === "save" ? m.cal_scope_edit() : m.cal_scope_delete()}>
      <p class="text-xs font-medium">{scopeStep === "save" ? m.cal_scope_edit() : m.cal_scope_delete()}</p>
      <div class="flex flex-wrap gap-1.5">
        {#if !(scopeStep === "save" && recurrenceDirty)}
          <button
            type="button"
            class="rounded-md border border-border bg-surface px-2.5 py-1 text-sm hover:bg-surface-muted"
            disabled={saving}
            onclick={() => (scopeStep === "save" ? save("this") : remove("this"))}
          >
            {m.cal_scope_this()}
          </button>
        {/if}
        <button
          type="button"
          class="rounded-md bg-accent px-2.5 py-1 text-sm text-accent-contrast hover:opacity-90"
          disabled={saving}
          onclick={() => (scopeStep === "save" ? save("all") : remove("all"))}
        >
          {m.cal_scope_all()}
        </button>
        <button type="button" class="rounded-md px-2.5 py-1 text-sm text-fg-muted hover:bg-surface" onclick={() => (scopeStep = null)}>
          {m.cal_cancel()}
        </button>
      </div>
    </div>
  {:else}
    <div class="flex items-center justify-between gap-2">
      {#if editor.mode === "edit"}
        <button type="button" class="inline-flex items-center gap-1 rounded-md px-2 py-1 text-sm text-danger hover:bg-danger-soft" onclick={askDelete} disabled={saving}>
          <Trash2 size={14} />
          {m.cal_delete()}
        </button>
      {:else}
        <span></span>
      {/if}
      <div class="flex gap-2">
        <button type="button" class="rounded-md px-3 py-1 text-sm text-fg-muted hover:bg-surface-muted" onclick={() => calendar.closeEditor()}>
          {m.cal_cancel()}
        </button>
        <button type="button" class="rounded-md bg-accent px-3 py-1 text-sm font-medium text-accent-contrast hover:opacity-90 disabled:opacity-60" onclick={submit} disabled={saving}>
          {m.cal_save()}
        </button>
      </div>
    </div>
  {/if}
</div>
