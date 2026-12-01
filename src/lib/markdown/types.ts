/**
 * Markdown-AST für Notizen. Der Renderer erzeugt daraus ausschließlich
 * Svelte-Elemente und Textknoten – es wird nie HTML-Quelltext eingefügt.
 */
export type Inline =
  | { type: "text"; text: string }
  | { type: "strong"; children: Inline[] }
  | { type: "em"; children: Inline[] }
  | { type: "del"; children: Inline[] }
  | { type: "code"; text: string }
  /** `href` ist bereits geprüft (http/https/mailto) oder `null` für unsichere Ziele. */
  | { type: "link"; href: string | null; children: Inline[] }
  | { type: "br" };

export interface ListItem {
  /** 0-basierte Zeile im Quelltext (für klickbare Checklisten). */
  line: number;
  /** `null` = normaler Listenpunkt, sonst Checklisten-Status. */
  checked: boolean | null;
  children: Block[];
}

export type Block =
  | { type: "heading"; level: 1 | 2 | 3 | 4 | 5 | 6; children: Inline[]; line: number }
  | { type: "paragraph"; children: Inline[]; line: number }
  | { type: "code"; lang: string; text: string; line: number }
  | { type: "quote"; children: Block[]; line: number }
  | { type: "list"; ordered: boolean; start: number; items: ListItem[]; line: number }
  | { type: "hr"; line: number };
