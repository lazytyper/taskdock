<script lang="ts">
  import { commands, type HealthInfo, type Locale, type ThemePreference, type WeekStart } from "../bindings";
  import DesktopSettings from "../components/settings/DesktopSettings.svelte";
  import ShortcutSettings from "../components/settings/ShortcutSettings.svelte";
  import Panel from "../components/ui/Panel.svelte";
  import ViewHeader from "../components/ui/ViewHeader.svelte";
  import { m } from "../i18n/index.svelte";
  import { call, errorMessage, isTauri } from "../ipc/client";
  import { settings } from "../stores/settings.svelte";

  let health = $state<HealthInfo | null>(null);
  let healthError = $state<string | null>(null);

  $effect(() => {
    if (!isTauri()) return;
    call(() => commands.health())
      .then((h) => (health = h))
      .catch((err: unknown) => (healthError = errorMessage(err)));
  });

  const themes: { value: ThemePreference; label: () => string }[] = [
    { value: "system", label: m.settings_theme_system },
    { value: "light", label: m.settings_theme_light },
    { value: "dark", label: m.settings_theme_dark },
  ];
  const locales: { value: Locale; label: string }[] = [
    { value: "de", label: "Deutsch" },
    { value: "en", label: "English" },
  ];
  const weekStarts: { value: WeekStart; label: () => string }[] = [
    { value: "monday", label: m.settings_week_start_monday },
    { value: "sunday", label: m.settings_week_start_sunday },
  ];

  const selectClass =
    "rounded-md border border-border bg-surface px-2 py-1.5 text-sm text-fg outline-none focus:border-accent";
</script>

<ViewHeader title={m.settings_heading()} />

<div class="@container grid max-w-3xl gap-4">
  <Panel title={m.settings_appearance()}>
    <div class="grid grid-cols-1 @lg:grid-cols-[180px_minmax(0,1fr)] items-center gap-x-4 gap-y-3 text-sm">
      <label for="setting-theme">{m.settings_theme()}</label>
      <select
        id="setting-theme"
        class={selectClass}
        value={settings.value.theme}
        onchange={(e) => settings.update({ theme: e.currentTarget.value as ThemePreference })}
      >
        {#each themes as t (t.value)}<option value={t.value}>{t.label()}</option>{/each}
      </select>

      <label for="setting-locale">{m.settings_language()}</label>
      <select
        id="setting-locale"
        class={selectClass}
        value={settings.value.locale}
        onchange={(e) => settings.update({ locale: e.currentTarget.value as Locale })}
      >
        {#each locales as l (l.value)}<option value={l.value}>{l.label}</option>{/each}
      </select>

      <label for="setting-week-start">{m.settings_week_start()}</label>
      <select
        id="setting-week-start"
        class={selectClass}
        value={settings.value.week_start}
        onchange={(e) => settings.update({ week_start: e.currentTarget.value as WeekStart })}
      >
        {#each weekStarts as w (w.value)}<option value={w.value}>{w.label()}</option>{/each}
      </select>

      <span>{m.settings_sound()}</span>
      <div class="grid gap-1">
        <label class="flex items-center gap-2" for="setting-sound-enabled">
          <input
            id="setting-sound-enabled"
            type="checkbox"
            data-testid="setting-sound-enabled"
            checked={settings.value.sound_enabled}
            onchange={(e) => settings.update({ sound_enabled: e.currentTarget.checked })}
          />
          {m.settings_sound_enabled()}
        </label>
        <p class="text-xs text-fg-muted">{m.settings_sound_hint()}</p>
      </div>
    </div>
    {#if settings.error}
      <p role="alert" class="mt-3 text-sm text-danger">{m.error_generic({ message: settings.error })}</p>
    {/if}
  </Panel>

  <DesktopSettings />

  <ShortcutSettings />

  <Panel title={m.settings_privacy()}>
    <p class="text-sm">{m.settings_privacy_text()}</p>
  </Panel>

  <Panel title={m.settings_about()}>
    {#if !isTauri()}
      <p class="text-sm text-fg-muted">{m.backend_unavailable()}</p>
    {:else if healthError}
      <p role="alert" class="text-sm text-danger">{m.error_generic({ message: healthError })}</p>
    {:else if health}
      <dl class="grid grid-cols-1 @lg:grid-cols-[180px_minmax(0,1fr)] gap-x-4 gap-y-1.5 text-sm">
        <dt class="text-fg-muted">{m.settings_app_version()}</dt>
        <dd>{health.app_version}</dd>
        <dt class="text-fg-muted">{m.settings_schema_version()}</dt>
        <dd>{health.schema_version}</dd>
        <dt class="text-fg-muted">{m.settings_sqlite_version()}</dt>
        <dd>{health.sqlite_version}{health.fts5_available ? " · FTS5" : ""}</dd>
        <dt class="text-fg-muted">{m.settings_db_path()}</dt>
        <dd class="font-mono text-xs break-all">{health.db_path}</dd>
      </dl>
    {:else}
      <p class="text-sm text-fg-muted">{m.loading()}</p>
    {/if}
  </Panel>
</div>
