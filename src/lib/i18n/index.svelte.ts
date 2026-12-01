import type { Locale } from "../bindings";
import { getLocale, setLocale } from "./paraglide/runtime.js";

export { m } from "./paraglide/messages.js";

const INTL_LOCALES: Record<Locale, string> = { de: "de-DE", en: "en-GB" };

class I18nState {
  /** Reaktiver Spiegel der Paraglide-Locale; Views hängen per `{#key}` daran. */
  locale = $state<Locale>(getLocale());

  set(locale: Locale): void {
    if (locale === this.locale) return;
    setLocale(locale, { reload: false });
    document.documentElement.lang = locale;
    this.locale = locale;
  }

  get intlLocale(): string {
    return INTL_LOCALES[this.locale];
  }
}

export const i18n = new I18nState();

export function formatDate(value: Date | string, options: Intl.DateTimeFormatOptions): string {
  const date = typeof value === "string" ? new Date(value) : value;
  return new Intl.DateTimeFormat(i18n.intlLocale, options).format(date);
}

export function formatTime(value: Date | string): string {
  return formatDate(value, { hour: "2-digit", minute: "2-digit" });
}

/** Formatiert einen reinen Kalendertag (`YYYY-MM-DD`) ohne Zeitzonenverschiebung. */
export function formatDay(day: string, options: Intl.DateTimeFormatOptions = { dateStyle: "medium" }): string {
  const [y, mo, d] = day.split("-").map(Number);
  return formatDate(new Date(y ?? 1970, (mo ?? 1) - 1, d ?? 1), options);
}
