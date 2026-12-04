import { commands, type AppSettings_Serialize as AppSettings, type SettingsPatch_Deserialize as SettingsPatch } from "../bindings";
import { i18n } from "../i18n/index.svelte";
import { call, errorMessage, isTauri } from "../ipc/client";
import { onDomainChanged } from "../ipc/events";
import { defaultBindings } from "../keyboard/actions";
import { applyTheme, resolveTheme, type ResolvedTheme } from "../utils/theme";

export const DEFAULT_WINDOW: AppSettings["window"] = {
  mode: "normal",
  side: "right",
  sidebar_width: 340,
  always_on_top: false,
  auto_hide: false,
  edge_reveal: false,
  monitor: null,
  close_to_tray: true,
};

const DEFAULTS: AppSettings = {
  theme: "system",
  locale: "de",
  week_start: "monday",
  sound_enabled: true,
  window: DEFAULT_WINDOW,
  shortcuts: defaultBindings(),
};

export class SettingsStore {
  value = $state<AppSettings>({ ...DEFAULTS });
  loaded = $state(false);
  error = $state<string | null>(null);
  systemPrefersDark = $state(false);

  resolvedTheme: ResolvedTheme = $derived(resolveTheme(this.value.theme, this.systemPrefersDark));

  /** Startet Theme-/Locale-Synchronisation; gibt eine Aufräumfunktion zurück. */
  init(): () => void {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    this.systemPrefersDark = media.matches;
    const onMedia = (e: MediaQueryListEvent) => (this.systemPrefersDark = e.matches);
    media.addEventListener("change", onMedia);

    const stopEffects = $effect.root(() => {
      $effect(() => applyTheme(this.resolvedTheme));
      $effect(() => i18n.set(this.value.locale));
    });
    const stopListening = onDomainChanged(["settings"], () => void this.load());
    void this.load();

    return () => {
      media.removeEventListener("change", onMedia);
      stopEffects();
      stopListening();
    };
  }

  async load(): Promise<void> {
    if (!isTauri()) {
      this.loaded = true;
      return;
    }
    try {
      this.value = await call(() => commands.getSettings());
      this.error = null;
    } catch (err) {
      this.error = errorMessage(err);
    } finally {
      this.loaded = true;
    }
  }

  async update(patch: SettingsPatch): Promise<void> {
    const previous = this.value;
    this.value = { ...previous, ...stripUndefined(patch) };
    if (!isTauri()) return;
    try {
      this.value = await call(() => commands.updateSettings(patch));
      this.error = null;
    } catch (err) {
      this.value = previous;
      this.error = errorMessage(err);
    }
  }
}

function stripUndefined(patch: SettingsPatch): Partial<AppSettings> {
  return Object.fromEntries(Object.entries(patch).filter(([, v]) => v != null)) as Partial<AppSettings>;
}

export const settings = new SettingsStore();
