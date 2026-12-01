<script lang="ts">
  import {
    commands,
    type RegistrationState,
    type ShortcutAction,
    type ShortcutBinding_Serialize as Binding,
    type ShortcutIssue_Serialize as Issue,
  } from "../../bindings";
  import { i18n, m } from "../../i18n/index.svelte";
  import { call, errorMessage, isTauri } from "../../ipc/client";
  import { acceleratorFromEvent, formatAccelerator } from "../../keyboard/accelerator";
  import { SHORTCUT_ACTIONS } from "../../keyboard/actions";
  import { desktop } from "../../stores/desktop.svelte";
  import { settings } from "../../stores/settings.svelte";
  import Panel from "../ui/Panel.svelte";

  const labels: Record<ShortcutAction, () => string> = {
    toggle_window: m.shortcut_action_toggle_window,
    quick_capture: m.shortcut_action_quick_capture,
    focus_search: m.shortcut_action_focus_search,
    focus_capture: m.shortcut_action_focus_capture,
    new_entry: m.shortcut_action_new_entry,
    goto_today: m.shortcut_action_goto_today,
    goto_tasks: m.shortcut_action_goto_tasks,
    goto_calendar: m.shortcut_action_goto_calendar,
    goto_notes: m.shortcut_action_goto_notes,
  };

  const stateTexts: Record<RegistrationState, () => string> = {
    registered: m.shortcut_state_registered,
    failed: m.shortcut_state_failed,
    unsupported: m.shortcut_state_unsupported,
    disabled: m.shortcut_state_disabled,
  };

  const bindings = $derived(settings.value.shortcuts);
  const caps = $derived(desktop.status?.capabilities ?? null);
  let recording = $state<ShortcutAction | null>(null);
  let issues = $state<Issue[]>([]);
  let localError = $state<string | null>(null);

  function accelerator(action: ShortcutAction): string | null {
    return bindings.find((b) => b.action === action)?.accelerator ?? null;
  }

  function registration(action: ShortcutAction) {
    return desktop.status?.shortcuts.find((s) => s.action === action) ?? null;
  }

  function issueText(issue: Issue): string {
    switch (issue.kind) {
      case "invalid":
        return m.shortcut_issue_invalid();
      case "needs_modifier":
        return m.shortcut_issue_needs_modifier();
      case "reserved":
        return m.shortcut_issue_reserved();
      default:
        return m.shortcut_issue_duplicate({ other: issue.other ? labels[issue.other]() : "" });
    }
  }

  async function assign(action: ShortcutAction, value: string | null) {
    const next: Binding[] = bindings.map((b) => (b.action === action ? { action, accelerator: value } : b));
    localError = null;
    if (isTauri()) {
      try {
        issues = await call(() => commands.checkShortcuts(next));
      } catch (err) {
        localError = errorMessage(err);
        return;
      }
      if (issues.length > 0) return;
    }
    await settings.update({ shortcuts: next });
    await desktop.load();
  }

  function startRecording(action: ShortcutAction) {
    issues = [];
    recording = action;
  }

  $effect(() => {
    const action = recording;
    if (!action) return;
    function onKeydown(event: KeyboardEvent) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        recording = null;
        return;
      }
      const accel = acceleratorFromEvent(event);
      if (!accel) return;
      recording = null;
      void assign(action!, accel);
    }
    window.addEventListener("keydown", onKeydown, true);
    return () => window.removeEventListener("keydown", onKeydown, true);
  });

  async function resetAll() {
    issues = [];
    await settings.update({
      shortcuts: SHORTCUT_ACTIONS.map((a) => ({ action: a.action, accelerator: a.defaultAccelerator })),
    });
    await desktop.load();
  }

  const buttonClass = "rounded-md border border-border px-2 py-1 text-xs text-fg hover:bg-surface-muted";
</script>

<Panel title={m.shortcut_title()}>
  <p class="mb-3 text-xs text-fg-muted">{m.shortcut_help()}</p>

  {#if caps?.needs_cli_shortcut_fallback}
    <div class="mb-4 rounded-md border border-border bg-surface-muted px-3 py-2 text-xs" data-testid="cli-fallback">
      <p class="font-medium">{m.shortcut_cli_title()}</p>
      <p class="mt-1 text-fg-muted">{m.shortcut_cli_text()}</p>
      <ul class="mt-1.5 grid gap-0.5 font-mono">
        <li>taskdock --toggle-sidebar</li>
        <li>taskdock --quick-capture</li>
      </ul>
    </div>
  {/if}

  <ul class="grid gap-2">
    {#each SHORTCUT_ACTIONS as info (info.action)}
      {@const reg = registration(info.action)}
      {@const rowIssues = issues.filter((i) => i.action === info.action)}
      <li class="grid grid-cols-1 @lg:grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1 text-sm">
        <div>
          <span>{labels[info.action]()}</span>
          <span class="ml-2 rounded bg-surface-muted px-1.5 py-0.5 text-[10px] text-fg-muted uppercase">
            {info.scope === "global" ? m.shortcut_scope_global() : m.shortcut_scope_app()}
          </span>
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            data-testid={`shortcut-${info.action}`}
            onclick={() => startRecording(info.action)}
            class="min-w-32 rounded-md border px-2 py-1 text-center font-mono text-xs
              {recording === info.action ? 'border-accent text-accent' : 'border-border text-fg'}"
          >
            {#if recording === info.action}
              {m.shortcut_recording()}
            {:else}
              {formatAccelerator(accelerator(info.action), i18n.locale) || m.shortcut_disabled()}
            {/if}
          </button>
          <button
            type="button"
            class={buttonClass}
            title={m.shortcut_reset()}
            onclick={() => void assign(info.action, info.defaultAccelerator)}
          >
            {m.shortcut_reset()}
          </button>
          <button type="button" class={buttonClass} onclick={() => void assign(info.action, null)}>
            {m.shortcut_off()}
          </button>
        </div>
        {#if info.scope === "global" && reg && accelerator(info.action)}
          <p class="@lg:col-span-2 text-xs {reg.state === 'failed' ? 'text-danger' : 'text-fg-muted'}">
            {stateTexts[reg.state]()}{reg.error && reg.state === "failed" ? ` (${reg.error})` : ""}
          </p>
        {/if}
        {#each rowIssues as issue (`${issue.kind}-${issue.other}`)}
          <p role="alert" class="@lg:col-span-2 text-xs text-danger">{issueText(issue)}</p>
        {/each}
      </li>
    {/each}
  </ul>

  {#if localError}
    <p role="alert" class="mt-3 text-sm text-danger">{m.error_generic({ message: localError })}</p>
  {/if}
  <div class="mt-4">
    <button type="button" class={buttonClass} onclick={() => void resetAll()}>{m.shortcut_reset_all()}</button>
  </div>
</Panel>
