<script lang="ts">
  import type { DesktopHint, DockSide, DisplayServer, FeatureSupport, WindowMode } from "../../bindings";
  import { m } from "../../i18n/index.svelte";
  import { desktop } from "../../stores/desktop.svelte";
  import { settings } from "../../stores/settings.svelte";
  import Panel from "../ui/Panel.svelte";

  const SIDEBAR_MIN = 280;
  const SIDEBAR_MAX = 440;

  const win = $derived(settings.value.window);
  const caps = $derived(desktop.status?.capabilities ?? null);
  const positioning = $derived(caps?.window_positioning ?? true);
  const alwaysOnTop = $derived<FeatureSupport>(caps?.always_on_top ?? "supported");
  const edgeReveal = $derived(caps?.edge_reveal ?? true);
  const sidebar = $derived(win.mode === "sidebar");
  let width = $state(settings.value.window.sidebar_width);

  $effect(() => {
    width = win.sidebar_width;
  });

  $effect(() => {
    void desktop.load();
  });

  const selectClass =
    "rounded-md border border-border bg-surface px-2 py-1.5 text-sm text-fg outline-none focus:border-accent disabled:opacity-50";

  function patch(change: Partial<typeof win>) {
    void settings.update({ window: { ...win, ...change } });
  }

  const serverNames: Record<DisplayServer, () => string> = {
    x11: () => "X11",
    wayland: () => "Wayland",
    xwayland: () => "Wayland (XWayland)",
    windows: () => "Windows",
    macos: () => "macOS",
    unknown: m.desktop_session_unknown,
  };

  const hintTexts: Record<DesktopHint, () => string> = {
    wayland_no_positioning: m.desktop_hint_wayland_no_positioning,
    wayland_no_global_shortcuts: m.desktop_hint_wayland_no_global_shortcuts,
    wayland_always_on_top_limited: m.desktop_hint_wayland_always_on_top_limited,
    wayland_no_edge_reveal: m.desktop_hint_wayland_no_edge_reveal,
    xwayland_global_shortcuts_limited: m.desktop_hint_xwayland_global_shortcuts_limited,
    unknown_session: m.desktop_hint_unknown_session,
  };
</script>

<Panel title={m.desktop_title()}>
  {#if caps}
    <p class="mb-3 text-sm text-fg-muted" data-testid="desktop-session">
      {m.desktop_session({ name: serverNames[caps.display_server]() })}
    </p>
    {#if caps.hints.length > 0}
      <ul class="mb-4 grid gap-1.5" aria-label={m.desktop_hints_label()}>
        {#each caps.hints as hint (hint)}
          <li class="rounded-md border border-border bg-surface-muted px-3 py-2 text-xs text-fg">
            {hintTexts[hint]()}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  <div class="grid grid-cols-1 @lg:grid-cols-[180px_minmax(0,1fr)] items-center gap-x-4 gap-y-3 text-sm">
    <label for="win-mode">{m.desktop_mode()}</label>
    <select
      id="win-mode"
      class={selectClass}
      value={win.mode}
      onchange={(e) => patch({ mode: e.currentTarget.value as WindowMode })}
    >
      <option value="normal">{m.desktop_mode_normal()}</option>
      <option value="sidebar">{m.desktop_mode_sidebar()}</option>
    </select>

    {#if sidebar}
      <label for="win-side">{m.desktop_side()}</label>
      <select
        id="win-side"
        class={selectClass}
        value={win.side}
        disabled={!positioning}
        onchange={(e) => patch({ side: e.currentTarget.value as DockSide })}
      >
        <option value="left">{m.desktop_side_left()}</option>
        <option value="right">{m.desktop_side_right()}</option>
      </select>

      <label for="win-width">{m.desktop_width()}</label>
      <div class="flex items-center gap-3">
        <input
          id="win-width"
          type="range"
          min={SIDEBAR_MIN}
          max={SIDEBAR_MAX}
          step="10"
          bind:value={width}
          onchange={() => patch({ sidebar_width: width })}
          class="w-56 accent-[var(--color-accent)]"
        />
        <span class="tabular-nums text-fg-muted">{m.desktop_width_value({ width })}</span>
      </div>

      <label for="win-monitor">{m.desktop_monitor()}</label>
      <select
        id="win-monitor"
        class={selectClass}
        value={win.monitor ?? ""}
        disabled={!positioning}
        onchange={(e) => patch({ monitor: e.currentTarget.value || null })}
      >
        <option value="">{m.desktop_monitor_auto()}</option>
        {#each desktop.monitors as mon (mon.id)}
          <option value={mon.id}>
            {m.desktop_monitor_item({
              name: mon.name ?? mon.id,
              width: mon.rect.width,
              height: mon.rect.height,
            })}{mon.primary ? ` · ${m.desktop_monitor_primary()}` : ""}
          </option>
        {/each}
      </select>

      <span>{m.desktop_behavior()}</span>
      <div class="grid gap-2">
        <label class="flex items-center gap-2">
          <input
            type="checkbox"
            checked={win.always_on_top}
            disabled={alwaysOnTop === "unsupported"}
            onchange={(e) => patch({ always_on_top: e.currentTarget.checked })}
          />
          {m.desktop_always_on_top()}
          {#if alwaysOnTop === "limited"}<span class="text-xs text-fg-muted">({m.desktop_limited()})</span>{/if}
        </label>
        <label class="flex items-center gap-2">
          <input
            type="checkbox"
            checked={win.auto_hide}
            onchange={(e) => patch({ auto_hide: e.currentTarget.checked })}
          />
          {m.desktop_auto_hide()}
        </label>
        <label class="flex items-center gap-2">
          <input
            type="checkbox"
            checked={win.edge_reveal}
            disabled={!edgeReveal}
            onchange={(e) => patch({ edge_reveal: e.currentTarget.checked })}
          />
          {m.desktop_edge_reveal()}
          {#if !edgeReveal}<span class="text-xs text-fg-muted">({m.desktop_unsupported()})</span>{/if}
        </label>
      </div>
    {/if}

    <span>{m.desktop_system()}</span>
    <div class="grid gap-2">
      <label class="flex items-center gap-2">
        <input
          type="checkbox"
          checked={win.close_to_tray && desktop.status?.tray !== "unavailable"}
          disabled={desktop.status?.tray === "unavailable"}
          onchange={(e) => patch({ close_to_tray: e.currentTarget.checked })}
        />
        {m.desktop_close_to_tray()}
      </label>
      <label class="flex items-center gap-2">
        <input
          type="checkbox"
          checked={desktop.autostart === true}
          disabled={desktop.autostart === null}
          onchange={(e) => void desktop.setAutostart(e.currentTarget.checked)}
        />
        {m.desktop_autostart()}
        {#if desktop.autostart === null}<span class="text-xs text-fg-muted">({m.desktop_unsupported()})</span>{/if}
      </label>
      {#if desktop.status}
        <p class="text-xs text-fg-muted" data-testid="tray-status">
          {desktop.status.tray === "active" ? m.desktop_tray_active() : m.desktop_tray_unavailable()}
        </p>
      {/if}
    </div>
  </div>

  {#if !positioning && sidebar}
    <p class="mt-3 text-xs text-fg-muted">{m.desktop_position_note()}</p>
  {/if}
  {#if desktop.error}
    <p role="alert" class="mt-3 text-sm text-danger">{m.error_generic({ message: desktop.error })}</p>
  {/if}

</Panel>
