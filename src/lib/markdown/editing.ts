export interface EditResult {
  value: string;
  selectionStart: number;
  selectionEnd: number;
}

const LIST_PREFIX = /^([ \t]*(?:>[ \t]?)*[ \t]*)(?:([-*+])|(\d{1,9})([.)]))([ \t]+)(\[[ xX]\][ \t]+)?/;

function lineBounds(value: string, pos: number): { start: number; end: number } {
  const start = value.lastIndexOf("\n", pos - 1) + 1;
  const nl = value.indexOf("\n", pos);
  return { start, end: nl === -1 ? value.length : nl };
}

/**
 * Enter in einem Listenpunkt: setzt die Liste mit gleichem Marker (Checkbox
 * unangehakt, Nummer +1) fort. Enter in einem leeren Listenpunkt beendet die Liste.
 * `null` = Standardverhalten des Textfelds.
 */
export function continueList(value: string, selectionStart: number, selectionEnd: number): EditResult | null {
  if (selectionStart !== selectionEnd) return null;
  const { start, end } = lineBounds(value, selectionStart);
  const line = value.slice(start, end);
  const m = LIST_PREFIX.exec(line);
  if (!m || selectionStart < start + m[0].length) return null;

  if (line.slice(m[0].length).trim() === "") {
    const cleared = value.slice(0, start) + value.slice(end);
    return { value: cleared, selectionStart: start, selectionEnd: start };
  }

  const [, indent = "", bullet, num, delimiter, spacing = " ", task] = m;
  const marker = bullet ?? `${Number.parseInt(num!, 10) + 1}${delimiter}`;
  const insert = `\n${indent}${marker}${spacing}${task ? "[ ] " : ""}`;
  const next = value.slice(0, selectionStart) + insert + value.slice(selectionEnd);
  const caret = selectionStart + insert.length;
  return { value: next, selectionStart: caret, selectionEnd: caret };
}

/**
 * Tab/Umschalt+Tab in Listenzeilen: rückt alle berührten Listenzeilen um zwei
 * Leerzeichen ein bzw. aus. Außerhalb von Listen `null`, damit Tab weiterhin den
 * Fokus wechselt (Tastaturbedienbarkeit).
 */
export function indentListLines(
  value: string,
  selectionStart: number,
  selectionEnd: number,
  outdent: boolean,
): EditResult | null {
  const first = lineBounds(value, selectionStart).start;
  const last = lineBounds(value, selectionEnd).end;
  const lines = value.slice(first, last).split("\n");
  if (!lines.every((l) => LIST_PREFIX.test(l) || l.trim() === "")) return null;
  if (!lines.some((l) => LIST_PREFIX.test(l))) return null;

  let deltaFirst = 0;
  let deltaTotal = 0;
  const changed = lines.map((l, idx) => {
    if (l.trim() === "") return l;
    let delta: number;
    let result: string;
    if (outdent) {
      const remove = Math.min(2, /^ */.exec(l)![0].length);
      result = l.slice(remove);
      delta = -remove;
    } else {
      result = `  ${l}`;
      delta = 2;
    }
    if (idx === 0) deltaFirst = delta;
    deltaTotal += delta;
    return result;
  });
  const next = value.slice(0, first) + changed.join("\n") + value.slice(last);
  return {
    value: next,
    selectionStart: Math.max(first, selectionStart + deltaFirst),
    selectionEnd: Math.max(first, selectionEnd + deltaTotal),
  };
}
