import { parseInline } from "./inline";
import type { Block, ListItem } from "./types";

interface Line {
  text: string;
  /** 0-basierte Zeile im Originalquelltext */
  line: number;
}

const FENCE = /^ {0,3}(`{3,}|~{3,})[ \t]*([^\s`]*)[^`]*$/;
const HEADING = /^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$/;
const HR = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;
const QUOTE = /^ {0,3}> ?/;
const LIST_ITEM = /^( {0,3})([-*+]|\d{1,9}[.)])(?:([ \t]+)(.*))?$/;
const TASK = /^\[([ xX])\](?:[ \t]+|$)/;

/** Zerlegt wie `toggleTaskAt` in Zeilen, damit Zeilennummern übereinstimmen. */
export function splitLines(source: string): string[] {
  return source.split(/\r\n|\r|\n/);
}

function isBlank(text: string): boolean {
  return text.trim() === "";
}

function leadingSpaces(text: string): number {
  return /^ */.exec(text)![0].length;
}

function expandTabs(text: string): string {
  return text.replace(/^\t+/, (tabs) => "    ".repeat(tabs.length));
}

interface ListMarker {
  indent: number;
  marker: string;
  ordered: boolean;
  /** Bullet-Zeichen bzw. `.`/`)` bei nummerierten Listen */
  kind: string;
  start: number;
  contentIndent: number;
  content: string;
}

function listMarker(text: string): ListMarker | null {
  const m = LIST_ITEM.exec(text);
  if (!m) return null;
  const marker = m[2]!;
  const ordered = /\d/.test(marker);
  const spacing = m[3]?.length ?? 1;
  const indent = m[1]!.length;
  return {
    indent,
    marker,
    ordered,
    kind: ordered ? marker.slice(-1) : marker,
    start: ordered ? Number.parseInt(marker, 10) : 1,
    contentIndent: indent + marker.length + (spacing > 4 ? 1 : spacing),
    content: m[4] ?? "",
  };
}

/** Kann `text` einen laufenden Absatz unterbrechen und einen neuen Block beginnen? */
function startsBlock(text: string): boolean {
  if (FENCE.test(text) || HEADING.test(text) || HR.test(text) || QUOTE.test(text)) return true;
  const marker = listMarker(text);
  return marker !== null && marker.content.trim() !== "" && (!marker.ordered || marker.start === 1);
}

function parseFence(lines: Line[], i: number, open: RegExpExecArray, out: Block[]): number {
  const fence = open[1]!;
  const indent = leadingSpaces(lines[i]!.text);
  const startLine = lines[i]!.line;
  const body: string[] = [];
  let j = i + 1;
  for (; j < lines.length; j++) {
    const text = lines[j]!.text;
    const close = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(text);
    if (close && close[1]![0] === fence[0] && close[1]!.length >= fence.length) {
      j++;
      break;
    }
    body.push(text.slice(Math.min(indent, leadingSpaces(text))));
  }
  out.push({ type: "code", lang: open[2]!.toLowerCase(), text: body.join("\n"), line: startLine });
  return j;
}

function parseQuote(lines: Line[], i: number, out: Block[]): number {
  const inner: Line[] = [];
  const startLine = lines[i]!.line;
  let j = i;
  for (; j < lines.length; j++) {
    const { text, line } = lines[j]!;
    const m = QUOTE.exec(text);
    if (m) {
      inner.push({ text: text.slice(m[0].length), line });
    } else if (!isBlank(text) && inner.length > 0 && !isBlank(inner[inner.length - 1]!.text) && !startsBlock(text)) {
      inner.push({ text, line });
    } else {
      break;
    }
  }
  out.push({ type: "quote", children: parseBlocks(inner), line: startLine });
  return j;
}

function parseList(lines: Line[], i: number, first: ListMarker, out: Block[]): number {
  const items: ListItem[] = [];
  const startLine = lines[i]!.line;
  let j = i;
  while (j < lines.length) {
    const { text, line } = lines[j]!;
    if (isBlank(text)) {
      let k = j;
      while (k < lines.length && isBlank(lines[k]!.text)) k++;
      const next = k < lines.length ? listMarker(lines[k]!.text) : null;
      if (next && next.ordered === first.ordered && next.kind === first.kind && !HR.test(lines[k]!.text)) {
        j = k;
        continue;
      }
      break;
    }
    const marker = listMarker(text);
    if (!marker || marker.ordered !== first.ordered || marker.kind !== first.kind || HR.test(text)) break;

    const itemLines: Line[] = [{ text: marker.content, line }];
    j++;
    while (j < lines.length) {
      const current = lines[j]!;
      if (isBlank(current.text)) {
        let k = j;
        while (k < lines.length && isBlank(lines[k]!.text)) k++;
        if (k < lines.length && leadingSpaces(lines[k]!.text) >= marker.contentIndent) {
          for (; j < k; j++) itemLines.push({ text: "", line: lines[j]!.line });
          continue;
        }
        break;
      }
      if (leadingSpaces(current.text) >= marker.contentIndent) {
        itemLines.push({ text: current.text.slice(marker.contentIndent), line: current.line });
        j++;
        continue;
      }
      const previous = itemLines[itemLines.length - 1]!;
      if (!isBlank(previous.text) && !startsBlock(current.text) && !listMarker(current.text)) {
        itemLines.push({ text: current.text.trimStart(), line: current.line });
        j++;
        continue;
      }
      break;
    }

    let checked: boolean | null = null;
    const task = TASK.exec(itemLines[0]!.text);
    if (task) {
      checked = task[1] !== " ";
      itemLines[0] = { ...itemLines[0]!, text: itemLines[0]!.text.slice(task[0].length) };
    }
    items.push({ line, checked, children: parseBlocks(itemLines) });
  }
  out.push({ type: "list", ordered: first.ordered, start: first.start, items, line: startLine });
  return j;
}

function parseBlocks(lines: Line[]): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const { text, line } = lines[i]!;
    if (isBlank(text)) {
      i++;
      continue;
    }

    const fence = FENCE.exec(text);
    if (fence) {
      i = parseFence(lines, i, fence, out);
      continue;
    }

    const heading = HEADING.exec(text);
    if (heading) {
      const level = heading[1]!.length as 1 | 2 | 3 | 4 | 5 | 6;
      out.push({ type: "heading", level, children: parseInline(heading[2] ?? ""), line });
      i++;
      continue;
    }

    if (HR.test(text)) {
      out.push({ type: "hr", line });
      i++;
      continue;
    }

    if (QUOTE.test(text)) {
      i = parseQuote(lines, i, out);
      continue;
    }

    const marker = listMarker(text);
    if (marker) {
      i = parseList(lines, i, marker, out);
      continue;
    }

    const paragraph: string[] = [text.trim()];
    i++;
    while (i < lines.length && !isBlank(lines[i]!.text) && !startsBlock(lines[i]!.text)) {
      paragraph.push(lines[i]!.text.trim());
      i++;
    }
    out.push({ type: "paragraph", children: parseInline(paragraph.join("\n")), line });
  }
  return out;
}

export function parseMarkdown(source: string): Block[] {
  return parseBlocks(splitLines(source).map((text, line) => ({ text: expandTabs(text), line })));
}
