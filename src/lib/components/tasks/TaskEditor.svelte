<script lang="ts">
  import CalendarPlus from "@lucide/svelte/icons/calendar-plus";
  import FileText from "@lucide/svelte/icons/file-text";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import { commands, type NoteSummary } from "../../bindings";
  import { formatDate, m } from "../../i18n/index.svelte";
  import { priorityLabel } from "../../i18n/labels";
  import { call } from "../../ipc/client";
  import { focus } from "../../stores/focus.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import { addDays } from "../../utils/dates";
  import {
    absoluteReminderOf,
    browserTimeZone,
    dueTimeOf,
    inputFromDetail,
    presetOfRecurrence,
    RECURRENCE_PRESETS,
    RECURRENCE_UNITS,
    recurrenceFromManual,
    recurrenceFromPreset,
    reminderOffsetsOf,
    TASK_WEEKDAY_CODES,
    type RecurrencePreset,
    type RecurrenceUnit,
    type TaskWeekdayCode,
    unitOfRecurrence,
    weekdayCodeOfDate,
  } from "../../utils/taskInput";
  import type { RecurrenceInput, SubtaskDto, TaskDetail } from "../../utils/taskTypes";

  let { taskId, onclose }: { taskId: string; onclose: () => void } = $props();

  const REMINDER_PRESETS = [0, 15, 60, 1440];
  type ReminderMode = "none" | "relative" | "absolute";

  let detail = $state<TaskDetail | null>(null);
  let linkedNotes = $state<NoteSummary[]>([]);
  let title = $state("");
  let description = $state("");
  let date = $state("");
  let time = $state("");
  let priority = $state("0");
  let category = $state("");
  let tagsText = $state("");
  let estimate = $state("");
  let reminderMode = $state<ReminderMode>("none");
  let reminder = $state("15");
  let reminderDate = $state("");
  let reminderTime = $state("09:00");
  let recurrence = $state<RecurrencePreset>("none");
  let weekdays = $state<TaskWeekdayCode[]>([]);
  let manualUnit = $state<RecurrenceUnit>("daily");
  let manualInterval = $state(1);
  let newSubtask = $state("");
  let extraDate = $state("");
  let extraDates = $state<string[]>([]);
  let schedulingExtras = $state(false);
  let titleInput: HTMLInputElement | undefined = $state();
  let dateInput: HTMLInputElement | undefined = $state();

  const mondayBase = new Date(2026, 0, 5);
  const weekdayNames = TASK_WEEKDAY_CODES.map((code, i) => ({
    code,
    label: formatDate(addDays(mondayBase, i), { weekday: "short" }),
  }));

  $effect(() => {
    const id = taskId;
    linkedNotes = [];
    extraDates = [];
    extraDate = "";
    void tasksStore.getDetail(id).then((loaded) => {
      if (!loaded || id !== taskId) return;
      detail = loaded;
      const input = inputFromDetail(loaded);
      title = loaded.title;
      description = loaded.description_md;
      date = loaded.scheduled_date ?? "";
      time = dueTimeOf(loaded) ?? "";
      priority = String(loaded.priority);
      category = loaded.category?.name ?? "";
      tagsText = loaded.tags.map((t) => t.name).join(" ");
      estimate = loaded.estimated_minutes ? String(loaded.estimated_minutes) : "";
      const offsets = reminderOffsetsOf(loaded);
      const absolute = absoluteReminderOf(loaded);
      if (offsets.length > 0) {
        reminderMode = "relative";
        reminder = String(offsets[0]);
        reminderDate = "";
        reminderTime = "09:00";
      } else if (absolute) {
        reminderMode = "absolute";
        reminderDate = absolute.date;
        reminderTime = absolute.time;
        reminder = "15";
      } else {
        reminderMode = "none";
        reminder = "15";
        reminderDate = "";
        reminderTime = "09:00";
      }
      recurrence = presetOfRecurrence(input.recurrence ?? null, loaded.scheduled_date) ?? "manual";
      manualUnit = unitOfRecurrence(input.recurrence ?? null);
      manualInterval = Math.max(1, input.recurrence?.spec.interval ?? 1);
      weekdays = ((input.recurrence?.spec.by_weekday ?? []) as TaskWeekdayCode[]).filter((c) =>
        (TASK_WEEKDAY_CODES as readonly string[]).includes(c),
      );
      if (
        (recurrence === "weekly" || recurrence === "biweekly" || (recurrence === "manual" && manualUnit === "weekly")) &&
        weekdays.length === 0
      ) {
        weekdays = [weekdayCodeOfDate(loaded.scheduled_date)];
      }
      queueMicrotask(() => {
        if (!loaded.scheduled_date && dateInput) dateInput.focus();
        else titleInput?.focus();
      });
    });
    void call(() => commands.listLinkedNotes("task", id))
      .then((notes) => {
        if (id === taskId) linkedNotes = notes;
      })
      .catch(() => {
        if (id === taskId) linkedNotes = [];
      });
  });

  const reminderOptions = $derived.by(() => {
    const values = new Set(REMINDER_PRESETS);
    const current = Number(reminder);
    if (reminderMode === "relative" && !values.has(current)) values.add(current);
    return [...values].sort((a, b) => a - b);
  });

  const showManualFields = $derived(recurrence === "manual");
  const showWeekdayChips = $derived(
    recurrence === "weekly" ||
      recurrence === "biweekly" ||
      (recurrence === "manual" && manualUnit === "weekly"),
  );

  function reminderLabel(minutes: number): string {
    if (minutes === 0) return m.tasks_reminder_at_time();
    if (minutes % 1440 === 0) return m.tasks_reminder_days({ days: minutes / 1440 });
    if (minutes % 60 === 0) return m.tasks_reminder_hours({ hours: minutes / 60 });
    return m.tasks_reminder_minutes({ minutes });
  }

  function recurrenceLabel(preset: RecurrencePreset): string {
    switch (preset) {
      case "none":
        return m.tasks_recurrence_none();
      case "hourly":
        return m.tasks_recurrence_hourly();
      case "daily":
        return m.tasks_recurrence_daily();
      case "weekdays":
        return m.tasks_recurrence_weekdays();
      case "weekly":
        return m.tasks_recurrence_weekly();
      case "biweekly":
        return m.tasks_recurrence_biweekly();
      case "monthly":
        return m.tasks_recurrence_monthly();
      case "yearly":
        return m.tasks_recurrence_yearly();
      case "manual":
        return m.tasks_recurrence_manual();
    }
  }

  function unitLabel(unit: RecurrenceUnit): string {
    switch (unit) {
      case "hourly":
        return m.tasks_recurrence_unit_hourly();
      case "daily":
        return m.tasks_recurrence_unit_daily();
      case "weekly":
        return m.tasks_recurrence_unit_weekly();
      case "monthly":
        return m.tasks_recurrence_unit_monthly();
      case "yearly":
        return m.tasks_recurrence_unit_yearly();
    }
  }

  function onRecurrenceChange(next: string) {
    const value = next as RecurrencePreset;
    recurrence = value;
    if (value === "manual") {
      if (weekdays.length === 0 && manualUnit === "weekly") {
        weekdays = [weekdayCodeOfDate(date || null)];
      }
      return;
    }
    if (value === "weekly" || value === "biweekly") {
      if (weekdays.length === 0) weekdays = [weekdayCodeOfDate(date || null)];
    } else {
      weekdays = [];
    }
    if (value === "hourly") {
      // Stündliche Serien brauchen eine Uhrzeit als Anker.
      if (time === "" && date !== "") {
        const now = new Date();
        time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
      }
    }
  }

  function onManualUnitChange(next: string) {
    manualUnit = next as RecurrenceUnit;
    if (manualUnit === "weekly" && weekdays.length === 0) {
      weekdays = [weekdayCodeOfDate(date || null)];
    }
    if (manualUnit === "hourly" && time === "" && date !== "") {
      const now = new Date();
      time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
    }
  }

  function toggleWeekday(code: TaskWeekdayCode) {
    weekdays = weekdays.includes(code) ? weekdays.filter((c) => c !== code) : [...weekdays, code];
    if (weekdays.length === 0) weekdays = [code];
  }

  function clearDate() {
    date = "";
    time = "";
    if (reminderMode === "relative") reminderMode = "none";
  }

  function addExtraDate() {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(extraDate)) return;
    if (extraDate === date || extraDates.includes(extraDate)) {
      extraDate = "";
      return;
    }
    extraDates = [...extraDates, extraDate].sort();
    extraDate = "";
  }

  function removeExtraDate(value: string) {
    extraDates = extraDates.filter((d) => d !== value);
  }

  async function scheduleExtras(): Promise<boolean> {
    if (extraDates.length === 0) return true;
    schedulingExtras = true;
    try {
      const created = await tasksStore.scheduleDates(taskId, extraDates);
      if (!created) return false;
      extraDates = [];
      return true;
    } finally {
      schedulingExtras = false;
    }
  }

  function buildRecurrence(): RecurrenceInput | null {
    if (recurrence === "manual") {
      return recurrenceFromManual(manualUnit, manualInterval, date === "" ? null : date, weekdays);
    }
    return recurrenceFromPreset(recurrence, date === "" ? null : date, weekdays);
  }

  async function save() {
    if (!detail || title.trim() === "") return;
    const base = inputFromDetail(detail);
    const minutes = Number.parseInt(estimate, 10);
    const relative =
      reminderMode === "relative" && date !== "" ? [Number(reminder)] : ([] as number[]);
    const saved = await tasksStore.saveInput(taskId, {
      ...base,
      title: title.trim(),
      description_md: description.trim() === "" ? null : description,
      priority: Number(priority) || null,
      category_name: category.trim() === "" ? null : category.trim().replace(/^@/, ""),
      tags: tagsText
        .split(/[\s,]+/)
        .map((t) => t.replace(/^#/, ""))
        .filter((t) => t !== ""),
      scheduled_date: date === "" ? null : date,
      due_time: date !== "" && time !== "" ? time : null,
      estimated_minutes: Number.isFinite(minutes) && minutes > 0 ? minutes : null,
      reminder_offsets: relative,
      reminder_date: reminderMode === "absolute" && reminderDate !== "" ? reminderDate : null,
      reminder_time:
        reminderMode === "absolute" && reminderDate !== ""
          ? reminderTime !== ""
            ? reminderTime
            : "09:00"
          : null,
      recurrence: buildRecurrence(),
      timezone: browserTimeZone(),
    });
    if (!saved) return;
    if (!(await scheduleExtras())) return;
    onclose();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void save();
    }
  }

  function updateSubtasks(next: TaskDetail | undefined) {
    if (next && detail) detail = { ...detail, subtasks: next.subtasks };
  }

  async function addSubtask() {
    const text = newSubtask.trim();
    if (text === "") return;
    newSubtask = "";
    updateSubtasks(await tasksStore.addSubtask(taskId, text));
  }

  async function toggleSubtask(subtask: SubtaskDto) {
    updateSubtasks(await tasksStore.setSubtaskDone(subtask.id, !subtask.is_done));
  }

  async function removeSubtask(subtask: SubtaskDto) {
    updateSubtasks(await tasksStore.deleteSubtask(subtask.id));
  }

  const fieldClass =
    "h-8 w-full rounded-md border border-border bg-surface px-2 text-sm text-fg outline-none focus:border-accent";
  const labelClass = "flex flex-col gap-1 text-xs font-medium text-fg-muted";
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="grid gap-3 border-t border-border bg-surface-muted/50 px-4 py-3"
  onkeydown={onKeydown}
  onsubmit={(event) => {
    event.preventDefault();
    void save();
  }}
  aria-label={m.tasks_action_details()}
>
  {#if detail}
    <label class={labelClass}>
      {m.tasks_editor_title()}
      <input bind:this={titleInput} bind:value={title} required class={fieldClass} />
    </label>
    <label class={labelClass}>
      {m.tasks_editor_description()}
      <textarea
        bind:value={description}
        rows="3"
        class="rounded-md border border-border bg-surface px-2 py-1.5 text-sm text-fg outline-none focus:border-accent"
      ></textarea>
    </label>
    <div class="grid grid-cols-2 gap-3 md:grid-cols-4">
      <label class={labelClass}>
        {m.tasks_editor_date()}
        <div class="flex items-center gap-1">
          <input bind:this={dateInput} type="date" bind:value={date} class={fieldClass} />
          {#if date !== ""}
            <button
              type="button"
              class="shrink-0 rounded-md px-2 py-1 text-xs text-fg-muted hover:bg-surface-muted hover:text-fg"
              title={m.tasks_editor_clear_date()}
              onclick={clearDate}
            >
              {m.tasks_editor_clear_date()}
            </button>
          {/if}
        </div>
      </label>
      <label class={labelClass}>
        {m.tasks_editor_time()}
        <input type="time" bind:value={time} disabled={date === ""} class={fieldClass} />
      </label>
      <label class={labelClass}>
        {m.tasks_editor_priority()}
        <select bind:value={priority} class={fieldClass}>
          {#each [0, 1, 2, 3] as level (level)}<option value={String(level)}>{priorityLabel(level)}</option>{/each}
        </select>
      </label>
      <label class={labelClass}>
        {m.tasks_editor_estimate()}
        <input type="number" min="1" bind:value={estimate} class={fieldClass} />
      </label>
      <label class={labelClass}>
        {m.tasks_editor_category()}
        <input bind:value={category} class={fieldClass} />
      </label>
      <label class="{labelClass} md:col-span-3">
        {m.tasks_editor_tags()}
        <input bind:value={tagsText} class={fieldClass} />
      </label>
      <label class={labelClass}>
        {m.tasks_editor_reminder()}
        <select
          value={reminderMode}
          onchange={(e) => (reminderMode = e.currentTarget.value as ReminderMode)}
          class={fieldClass}
        >
          <option value="none">{m.tasks_reminder_none()}</option>
          <option value="relative" disabled={date === ""}>{m.tasks_reminder_relative()}</option>
          <option value="absolute">{m.tasks_reminder_absolute()}</option>
        </select>
      </label>
      {#if reminderMode === "relative"}
        <label class={labelClass}>
          {m.tasks_reminder_offset()}
          <select bind:value={reminder} class={fieldClass}>
            {#each reminderOptions as minutes (minutes)}<option value={String(minutes)}>{reminderLabel(minutes)}</option>{/each}
          </select>
        </label>
      {:else if reminderMode === "absolute"}
        <label class={labelClass}>
          {m.tasks_reminder_date()}
          <input type="date" bind:value={reminderDate} required class={fieldClass} />
        </label>
        <label class={labelClass}>
          {m.tasks_reminder_time()}
          <input type="time" bind:value={reminderTime} class={fieldClass} />
        </label>
      {/if}
      <label class={labelClass}>
        {m.tasks_editor_recurrence()}
        <select
          value={recurrence}
          onchange={(e) => onRecurrenceChange(e.currentTarget.value)}
          class={fieldClass}
        >
          {#each RECURRENCE_PRESETS as preset (preset)}<option value={preset}>{recurrenceLabel(preset)}</option>{/each}
        </select>
      </label>
    </div>

    {#if showManualFields}
      <div class="flex flex-wrap items-center gap-2 text-sm">
        <span>{m.tasks_recurrence_every()}</span>
        <input
          type="number"
          min="1"
          max="999"
          class="{fieldClass} w-16"
          aria-label={m.tasks_recurrence_interval_label()}
          bind:value={manualInterval}
        />
        <select
          class="{fieldClass} w-auto"
          aria-label={m.tasks_recurrence_unit_label()}
          value={manualUnit}
          onchange={(e) => onManualUnitChange(e.currentTarget.value)}
        >
          {#each RECURRENCE_UNITS as unit (unit)}
            <option value={unit}>{unitLabel(unit)}</option>
          {/each}
        </select>
      </div>
    {/if}

    {#if showWeekdayChips}
      <div class="flex flex-wrap gap-1" role="group" aria-label={m.tasks_recurrence_weekdays_label()}>
        {#each weekdayNames as day (day.code)}
          {@const on = weekdays.includes(day.code)}
          <button
            type="button"
            aria-pressed={on}
            class="rounded-md border px-2 py-0.5 text-xs {on
              ? 'border-accent bg-accent text-accent-contrast'
              : 'border-border bg-surface hover:bg-surface-muted'}"
            onclick={() => toggleWeekday(day.code)}
          >
            {day.label}
          </button>
        {/each}
      </div>
    {/if}

    <fieldset class="grid gap-1.5">
      <legend class="mb-1 text-xs font-medium text-fg-muted">{m.tasks_extra_dates()}</legend>
      <p class="text-xs text-fg-muted">{m.tasks_extra_dates_hint()}</p>
      <div class="flex flex-wrap items-center gap-2">
        <input type="date" bind:value={extraDate} class="{fieldClass} max-w-44" aria-label={m.tasks_extra_dates_add()} />
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-xs hover:bg-surface-muted"
          onclick={addExtraDate}
        >
          <CalendarPlus size={12} />
          {m.tasks_extra_dates_add()}
        </button>
      </div>
      {#if extraDates.length > 0}
        <ul class="flex flex-wrap gap-1">
          {#each extraDates as d (d)}
            <li class="inline-flex items-center gap-1 rounded-md bg-surface px-2 py-0.5 text-xs">
              {formatDate(`${d}T12:00:00`, { dateStyle: "medium" })}
              <button
                type="button"
                class="rounded p-0.5 text-fg-muted hover:text-fg"
                title={m.tasks_extra_dates_remove()}
                aria-label={m.tasks_extra_dates_remove()}
                onclick={() => removeExtraDate(d)}
              >
                <X size={12} />
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </fieldset>

    <fieldset class="grid gap-1">
      <legend class="mb-1 text-xs font-medium text-fg-muted">{m.tasks_editor_subtasks()}</legend>
      {#each detail.subtasks as subtask (subtask.id)}
        <div class="group flex items-center gap-2 text-sm">
          <input type="checkbox" checked={subtask.is_done} onchange={() => toggleSubtask(subtask)} />
          <span class={subtask.is_done ? "text-fg-muted line-through" : ""}>{subtask.title}</span>
          <button
            type="button"
            class="ml-auto rounded p-0.5 text-fg-muted opacity-0 group-hover:opacity-100 focus:opacity-100"
            title={m.tasks_editor_subtask_delete()}
            aria-label={m.tasks_editor_subtask_delete()}
            onclick={() => removeSubtask(subtask)}
          >
            <X size={14} />
          </button>
        </div>
      {/each}
      <div class="flex items-center gap-2">
        <Plus size={14} class="text-fg-muted" />
        <input
          bind:value={newSubtask}
          placeholder={m.tasks_editor_subtask_add()}
          aria-label={m.tasks_editor_subtask_add()}
          class="h-7 flex-1 bg-transparent text-sm outline-none placeholder:text-fg-muted"
          onkeydown={(event) => {
            if (event.key === "Enter" && !event.ctrlKey && !event.metaKey) {
              event.preventDefault();
              event.stopPropagation();
              void addSubtask();
            }
          }}
        />
      </div>
    </fieldset>

    {#if linkedNotes.length > 0}
      <fieldset class="grid gap-1">
        <legend class="mb-1 text-xs font-medium text-fg-muted">{m.tasks_linked_notes()}</legend>
        <ul class="grid gap-0.5">
          {#each linkedNotes as note (note.id)}
            <li>
              <button
                type="button"
                class="inline-flex max-w-full items-center gap-1.5 rounded-md px-1 py-0.5 text-sm hover:bg-surface-muted hover:text-accent"
                title={m.tasks_open_linked_note({ title: note.title })}
                onclick={() => focus.open({ type: "note", id: note.id, archived: note.is_archived })}
              >
                <FileText size={13} class="shrink-0 text-fg-muted" />
                <span class="truncate {note.is_archived ? 'text-fg-muted' : ''}">{note.title}</span>
              </button>
            </li>
          {/each}
        </ul>
      </fieldset>
    {/if}

    <div class="flex justify-end gap-2">
      <button type="button" onclick={onclose} class="rounded-lg px-3 py-1.5 text-sm text-fg-muted hover:bg-surface-muted">
        {m.tasks_editor_cancel()}
      </button>
      <button
        type="submit"
        disabled={schedulingExtras}
        class="rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast disabled:opacity-50"
      >
        {m.tasks_editor_save()}
      </button>
    </div>
  {:else}
    <p class="text-sm text-fg-muted">{m.loading()}</p>
  {/if}
</form>
