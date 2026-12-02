<script lang="ts">
  import FileText from "@lucide/svelte/icons/file-text";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import { commands, type NoteSummary } from "../../bindings";
  import { m } from "../../i18n/index.svelte";
  import { priorityLabel } from "../../i18n/labels";
  import { call } from "../../ipc/client";
  import { focus } from "../../stores/focus.svelte";
  import { tasksStore } from "../../stores/tasks.svelte";
  import {
    browserTimeZone,
    dueTimeOf,
    inputFromDetail,
    presetOfRecurrence,
    RECURRENCE_PRESETS,
    recurrenceFromPreset,
    reminderOffsetsOf,
    type RecurrencePreset,
  } from "../../utils/taskInput";
  import type { RecurrenceInput, SubtaskDto, TaskDetail } from "../../utils/taskTypes";

  let { taskId, onclose }: { taskId: string; onclose: () => void } = $props();

  const REMINDER_PRESETS = [0, 15, 60, 1440];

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
  let reminder = $state("none");
  let recurrence = $state<RecurrencePreset | "custom">("none");
  let customRule: RecurrenceInput | null = null;
  let newSubtask = $state("");
  let titleInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    const id = taskId;
    linkedNotes = [];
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
      reminder = offsets.length > 0 ? String(offsets[0]) : "none";
      customRule = input.recurrence ?? null;
      recurrence = presetOfRecurrence(input.recurrence ?? null, loaded.scheduled_date) ?? "custom";
      queueMicrotask(() => titleInput?.focus());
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
    if (reminder !== "none" && !values.has(current)) values.add(current);
    return [...values].sort((a, b) => a - b);
  });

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
    }
  }

  async function save() {
    if (!detail || title.trim() === "") return;
    const base = inputFromDetail(detail);
    const minutes = Number.parseInt(estimate, 10);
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
      reminder_offsets: date === "" || reminder === "none" ? [] : [Number(reminder)],
      recurrence: recurrence === "custom" ? customRule : recurrenceFromPreset(recurrence, date === "" ? null : date),
      timezone: browserTimeZone(),
    });
    if (saved) onclose();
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
        <input type="date" bind:value={date} class={fieldClass} />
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
        <select bind:value={reminder} disabled={date === ""} class={fieldClass}>
          <option value="none">{m.tasks_reminder_none()}</option>
          {#each reminderOptions as minutes (minutes)}<option value={String(minutes)}>{reminderLabel(minutes)}</option>{/each}
        </select>
      </label>
      <label class={labelClass}>
        {m.tasks_editor_recurrence()}
        <select bind:value={recurrence} class={fieldClass}>
          {#each RECURRENCE_PRESETS as preset (preset)}<option value={preset}>{recurrenceLabel(preset)}</option>{/each}
          {#if recurrence === "custom"}
            <option value="custom">{m.tasks_editor_recurrence_custom({ rule: detail.recurrence?.rrule_text ?? "" })}</option>
          {/if}
        </select>
      </label>
    </div>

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
      <button type="submit" class="rounded-lg bg-accent px-3 py-1.5 text-sm font-medium text-accent-contrast">
        {m.tasks_editor_save()}
      </button>
    </div>
  {:else}
    <p class="text-sm text-fg-muted">{m.loading()}</p>
  {/if}
</form>
