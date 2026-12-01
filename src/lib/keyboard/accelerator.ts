/**
 * Accelerator-Strings (`Ctrl+Alt+Shift+Super+Taste`) – Gegenstück zu `core::desktop::shortcuts`.
 * Reihenfolge der Modifikatoren und Tastennamen entsprechen der kanonischen Form des Backends.
 */

export interface Accelerator {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  meta: boolean;
  key: string;
}

type KeyEventLike = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const NAMED_FROM_CODE: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Tab: "Tab",
  Escape: "Escape",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Comma: "Comma",
  Period: "Period",
  Slash: "Slash",
  Backslash: "Backslash",
  Semicolon: "Semicolon",
  Quote: "Quote",
  Minus: "Minus",
  Equal: "Equal",
  BracketLeft: "BracketLeft",
  BracketRight: "BracketRight",
  Backquote: "Backquote",
};

const NAMED_KEYS = new Set(Object.values(NAMED_FROM_CODE));

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta", "AltGraph", "OS", "Super"]);

const KEY_ALIASES: Record<string, string> = {
  " ": "Space",
  spacebar: "Space",
  return: "Enter",
  esc: "Escape",
  del: "Delete",
  ins: "Insert",
  arrowup: "Up",
  arrowdown: "Down",
  arrowleft: "Left",
  arrowright: "Right",
  ",": "Comma",
  ".": "Period",
  "/": "Slash",
  "\\": "Backslash",
  ";": "Semicolon",
  "'": "Quote",
  "-": "Minus",
  "=": "Equal",
  "[": "BracketLeft",
  "]": "BracketRight",
  "`": "Backquote",
};

function canonicalKey(raw: string): string | null {
  const alias = KEY_ALIASES[raw.toLowerCase()];
  if (alias) return alias;
  const named = [...NAMED_KEYS].find((k) => k.toLowerCase() === raw.toLowerCase());
  if (named) return named;
  if (/^[a-z0-9]$/i.test(raw)) return raw.toUpperCase();
  const fn = /^f(\d{1,2})$/i.exec(raw);
  if (fn && Number(fn[1]) >= 1 && Number(fn[1]) <= 24) return `F${Number(fn[1])}`;
  return null;
}

export function parseAccelerator(input: string): Accelerator | null {
  const acc: Accelerator = { ctrl: false, alt: false, shift: false, meta: false, key: "" };
  const parts = input.split("+").map((p) => p.trim());
  if (parts.some((p) => p === "")) return null;
  let key: string | null = null;
  for (const part of parts) {
    switch (part.toLowerCase()) {
      case "ctrl":
      case "control":
      case "commandorcontrol":
      case "cmdorctrl":
        acc.ctrl = true;
        break;
      case "alt":
      case "option":
        acc.alt = true;
        break;
      case "shift":
        acc.shift = true;
        break;
      case "super":
      case "meta":
      case "cmd":
      case "command":
      case "win":
        acc.meta = true;
        break;
      default:
        if (key !== null) return null;
        key = canonicalKey(part);
        if (key === null) return null;
    }
  }
  if (key === null) return null;
  acc.key = key;
  return acc;
}

export function canonicalAccelerator(acc: Accelerator): string {
  const mods = [acc.ctrl && "Ctrl", acc.alt && "Alt", acc.shift && "Shift", acc.meta && "Super"].filter(Boolean);
  return [...mods, acc.key].join("+");
}

/** Taste eines Tastaturereignisses im kanonischen Namensraum; `null` für reine Modifikatoren. */
export function keyFromEvent(event: Pick<KeyboardEvent, "key" | "code">): string | null {
  if (MODIFIER_KEYS.has(event.key)) return null;
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(event.code);
  if (digit) return digit[1] ?? null;
  const named = NAMED_FROM_CODE[event.code];
  if (named) return named;
  if (/^F\d{1,2}$/.test(event.code)) return event.code;
  if (/^[a-z0-9]$/i.test(event.key)) return event.key.toUpperCase();
  const letter = /^Key([A-Z])$/.exec(event.code);
  return letter?.[1] ?? null;
}

/** Aufgenommene Tastenkombination oder `null`, solange nur Modifikatoren gedrückt sind. */
export function acceleratorFromEvent(event: KeyEventLike): string | null {
  const key = keyFromEvent(event);
  if (!key) return null;
  return canonicalAccelerator({
    ctrl: event.ctrlKey,
    alt: event.altKey,
    shift: event.shiftKey,
    meta: event.metaKey,
    key,
  });
}

/**
 * Passt das Ereignis auf den Accelerator? `Ctrl` erfüllt auch die Cmd-Taste, solange der
 * Accelerator selbst keine Super-Taste verlangt (macOS-Konvention der bisherigen Kürzel).
 */
export function matchesAccelerator(event: KeyEventLike, accelerator: string | null): boolean {
  if (!accelerator) return false;
  const acc = parseAccelerator(accelerator);
  if (!acc) return false;
  const key = keyFromEvent(event);
  if (key !== acc.key) return false;
  const ctrl = event.ctrlKey || (event.metaKey && !acc.meta);
  const meta = acc.meta && event.metaKey;
  return ctrl === acc.ctrl && event.altKey === acc.alt && event.shiftKey === acc.shift && (acc.meta ? meta : true);
}

const DISPLAY_DE: Record<string, string> = {
  Ctrl: "Strg",
  Escape: "Esc",
  Delete: "Entf",
  Up: "↑",
  Down: "↓",
  Left: "←",
  Right: "→",
  Space: "Leertaste",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backquote: "`",
};

const DISPLAY_EN: Record<string, string> = { ...DISPLAY_DE, Ctrl: "Ctrl", Delete: "Del", Space: "Space" };

export function formatAccelerator(accelerator: string | null, locale: "de" | "en"): string {
  if (!accelerator) return "";
  const table = locale === "de" ? DISPLAY_DE : DISPLAY_EN;
  return accelerator
    .split("+")
    .map((part) => table[part] ?? part)
    .join("+");
}
