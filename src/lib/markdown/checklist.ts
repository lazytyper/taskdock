const TASK_LINE = /^([ \t]*(?:>[ \t]?)*[ \t]*(?:[-*+]|\d{1,9}[.)])[ \t]+)\[([ xX])\]/;

/**
 * Schaltet den Checklisten-Punkt in Zeile `line` (0-basiert) um und gibt den neuen
 * Quelltext zurück. Zeilenenden bleiben unverändert. `null`, wenn die Zeile (z. B.
 * nach zwischenzeitlicher Bearbeitung) kein Checklisten-Punkt mehr ist.
 */
export function toggleTaskAt(source: string, line: number, checked?: boolean): string | null {
  const parts = source.split(/(\r\n|\r|\n)/);
  const index = line * 2;
  const text = parts[index];
  if (text === undefined) return null;
  const m = TASK_LINE.exec(text);
  if (!m) return null;
  const next = checked ?? m[2] === " ";
  parts[index] = `${m[1]}[${next ? "x" : " "}]${text.slice(m[0].length)}`;
  return parts.join("");
}

/** Anzahl erledigter und aller Checklisten-Punkte (außerhalb von Codeblöcken). */
export function countTasks(source: string): { done: number; total: number } {
  let done = 0;
  let total = 0;
  let fence: string | null = null;
  for (const text of source.split(/\r\n|\r|\n/)) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(text);
    if (f) {
      if (fence === null) fence = f[1]!;
      else if (f[1]![0] === fence[0] && f[1]!.length >= fence.length) fence = null;
      continue;
    }
    if (fence !== null) continue;
    const m = TASK_LINE.exec(text);
    if (m) {
      total++;
      if (m[2] !== " ") done++;
    }
  }
  return { done, total };
}
