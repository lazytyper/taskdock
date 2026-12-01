import type { Inline } from "./types";
import { safeExternalUrl } from "./url";

const ESCAPABLE = new Set("\\`*_{}[]()#+-.!~>|<\"'".split(""));
const BARE_URL = /^(?:https?:\/\/|www\.)[^\s<>"]+/i;
const ANGLE_LINK = /^<((?:https?|mailto):[^\s<>]+)>/i;
const TRAILING_PUNCTUATION = /[.,;:!?'"*_~]+$/;

function isWhitespace(ch: string | undefined): boolean {
  return ch === undefined || /\s/.test(ch);
}

function isWordChar(ch: string | undefined): boolean {
  return ch !== undefined && /[\p{L}\p{N}]/u.test(ch);
}

/** Entfernt Satzzeichen und unbalancierte schließende Klammern am Ende einer nackten URL. */
function trimBareUrl(url: string): string {
  let result = url.replace(TRAILING_PUNCTUATION, "");
  while (result.endsWith(")")) {
    const open = (result.match(/\(/g) ?? []).length;
    const close = (result.match(/\)/g) ?? []).length;
    if (close <= open) break;
    result = result.slice(0, -1).replace(TRAILING_PUNCTUATION, "");
  }
  return result;
}

/** Index der zu `[` an `start` passenden `]` (verschachtelte Klammern, Escapes, Code-Spans). */
function findClosingBracket(src: string, start: number): number {
  let depth = 0;
  for (let i = start; i < src.length; i++) {
    const ch = src[i];
    if (ch === "\\") {
      i++;
    } else if (ch === "`") {
      const run = /^`+/.exec(src.slice(i))![0];
      const end = src.indexOf(run, i + run.length);
      if (end !== -1) i = end + run.length - 1;
    } else if (ch === "[") {
      depth++;
    } else if (ch === "]") {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** Parst `(url "titel")` ab `start` (zeigt auf `(`); liefert Ziel und Endindex. */
function parseLinkTarget(src: string, start: number): { href: string; end: number } | null {
  let i = start + 1;
  while (src[i] === " ") i++;
  let href = "";
  if (src[i] === "<") {
    const close = src.indexOf(">", i);
    if (close === -1) return null;
    href = src.slice(i + 1, close);
    i = close + 1;
  } else {
    let depth = 0;
    const begin = i;
    for (; i < src.length; i++) {
      const ch = src[i]!;
      if (ch === "\\") {
        i++;
        continue;
      }
      if (/\s/.test(ch)) break;
      if (ch === "(") depth++;
      if (ch === ")") {
        if (depth === 0) break;
        depth--;
      }
    }
    href = src.slice(begin, i);
  }
  while (src[i] === " ") i++;
  const quote = src[i];
  if (quote === '"' || quote === "'") {
    const close = src.indexOf(quote, i + 1);
    if (close === -1) return null;
    i = close + 1;
    while (src[i] === " ") i++;
  }
  if (src[i] !== ")") return null;
  return { href, end: i + 1 };
}

interface Delimiter {
  marker: string;
  type: "strong" | "em" | "del";
}

const DELIMITERS: Delimiter[] = [
  { marker: "**", type: "strong" },
  { marker: "__", type: "strong" },
  { marker: "~~", type: "del" },
  { marker: "*", type: "em" },
  { marker: "_", type: "em" },
];

/** Sucht das schließende Gegenstück zu einem Hervorhebungs-Marker (überspringt Code-Spans). */
function findCloser(src: string, from: number, marker: string): number {
  for (let i = from; i < src.length; i++) {
    const ch = src[i];
    if (ch === "\\") {
      i++;
      continue;
    }
    if (ch === "`") {
      const run = /^`+/.exec(src.slice(i))![0];
      const end = src.indexOf(run, i + run.length);
      if (end !== -1) i = end + run.length - 1;
      continue;
    }
    if (!src.startsWith(marker, i)) continue;
    // Bei einfachem Marker nicht die Hälfte eines doppelten treffen (`*a **b** c*`).
    if (marker.length === 1 && src[i + 1] === marker) {
      i++;
      continue;
    }
    if (isWhitespace(src[i - 1])) continue;
    if (marker[0] === "_" && isWordChar(src[i + marker.length])) continue;
    return i;
  }
  return -1;
}

export function parseInline(src: string, allowLinks = true): Inline[] {
  const out: Inline[] = [];
  let text = "";
  const flush = () => {
    if (text) out.push({ type: "text", text });
    text = "";
  };

  let i = 0;
  while (i < src.length) {
    const ch = src[i]!;
    const rest = src.slice(i);

    if (ch === "\\" && i + 1 < src.length && ESCAPABLE.has(src[i + 1]!)) {
      text += src[i + 1];
      i += 2;
      continue;
    }

    if (ch === "\n") {
      flush();
      out.push({ type: "br" });
      i++;
      continue;
    }

    if (ch === "`") {
      const run = /^`+/.exec(rest)![0];
      const end = src.indexOf(run, i + run.length);
      if (end !== -1 && src[end + run.length] !== "`") {
        let code = src.slice(i + run.length, end).replace(/\n/g, " ");
        if (code.length > 2 && code.startsWith(" ") && code.endsWith(" ") && code.trim() !== "") {
          code = code.slice(1, -1);
        }
        flush();
        out.push({ type: "code", text: code });
        i = end + run.length;
        continue;
      }
      text += run;
      i += run.length;
      continue;
    }

    if (allowLinks && ch === "[") {
      const close = findClosingBracket(src, i);
      if (close !== -1 && src[close + 1] === "(") {
        const target = parseLinkTarget(src, close + 1);
        if (target) {
          flush();
          out.push({
            type: "link",
            href: safeExternalUrl(target.href.replace(/\\(.)/g, "$1")),
            children: parseInline(src.slice(i + 1, close), false),
          });
          i = target.end;
          continue;
        }
      }
    }

    if (allowLinks && ch === "<") {
      const angle = ANGLE_LINK.exec(rest);
      if (angle) {
        flush();
        out.push({
          type: "link",
          href: safeExternalUrl(angle[1]!),
          children: [{ type: "text", text: angle[1]! }],
        });
        i += angle[0].length;
        continue;
      }
    }

    if (allowLinks && (ch === "h" || ch === "H" || ch === "w" || ch === "W") && !isWordChar(src[i - 1])) {
      const bare = BARE_URL.exec(rest);
      if (bare) {
        const url = trimBareUrl(bare[0]);
        const href = safeExternalUrl(url);
        if (href && url.length > 4) {
          flush();
          out.push({ type: "link", href, children: [{ type: "text", text: url }] });
          i += url.length;
          continue;
        }
      }
    }

    if (ch === "*" || ch === "_" || ch === "~") {
      const delimiter = DELIMITERS.find((d) => rest.startsWith(d.marker));
      if (delimiter) {
        const { marker } = delimiter;
        const opensWord = !isWhitespace(src[i + marker.length]);
        const intraword = marker[0] === "_" && isWordChar(src[i - 1]);
        if (opensWord && !intraword) {
          const close = findCloser(src, i + marker.length, marker);
          if (close > i + marker.length) {
            flush();
            out.push({
              type: delimiter.type,
              children: parseInline(src.slice(i + marker.length, close), allowLinks),
            });
            i = close + marker.length;
            continue;
          }
        }
        text += marker;
        i += marker.length;
        continue;
      }
    }

    text += ch;
    i++;
  }
  flush();
  return out;
}
