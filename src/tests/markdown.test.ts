import { describe, expect, it } from "vitest";
import { countTasks, toggleTaskAt } from "../lib/markdown/checklist";
import { parseInline } from "../lib/markdown/inline";
import { parseMarkdown } from "../lib/markdown/parse";
import type { Block, Inline } from "../lib/markdown/types";
import { safeExternalUrl } from "../lib/markdown/url";

function text(inlines: Inline[]): string {
  return inlines
    .map((i) => {
      switch (i.type) {
        case "text":
        case "code":
          return i.text;
        case "br":
          return "\n";
        default:
          return text(i.children);
      }
    })
    .join("");
}

function links(blocks: Block[]): (string | null)[] {
  const out: (string | null)[] = [];
  const walkInline = (inlines: Inline[]) => {
    for (const i of inlines) {
      if (i.type === "link") out.push(i.href);
      if ("children" in i) walkInline(i.children);
    }
  };
  const walk = (bs: Block[]) => {
    for (const b of bs) {
      if (b.type === "heading" || b.type === "paragraph") walkInline(b.children);
      if (b.type === "quote") walk(b.children);
      if (b.type === "list") for (const item of b.items) walk(item.children);
    }
  };
  walk(blocks);
  return out;
}

describe("parseMarkdown – Blöcke", () => {
  it("erkennt Überschriften, aber keine #tags", () => {
    const blocks = parseMarkdown("# Titel\n## Unter ##\n#familie ist ein Tag");
    expect(blocks.map((b) => b.type)).toEqual(["heading", "heading", "paragraph"]);
    expect(blocks[0]).toMatchObject({ level: 1, line: 0 });
    expect(blocks[1]).toMatchObject({ level: 2 });
    expect(text((blocks[1] as Extract<Block, { type: "heading" }>).children)).toBe("Unter");
  });

  it("parst Listen, nummerierte Listen und Verschachtelung", () => {
    const blocks = parseMarkdown("- a\n- b\n  - b1\n  - b2\n- c\n\n3. drei\n4. vier");
    expect(blocks).toHaveLength(2);
    const bullets = blocks[0] as Extract<Block, { type: "list" }>;
    expect(bullets.ordered).toBe(false);
    expect(bullets.items).toHaveLength(3);
    const nested = bullets.items[1]!.children[1] as Extract<Block, { type: "list" }>;
    expect(nested.type).toBe("list");
    expect(nested.items.map((i) => i.line)).toEqual([2, 3]);
    expect(blocks[1]).toMatchObject({ type: "list", ordered: true, start: 3 });
  });

  it("erkennt Checklisten mit Zeilennummern", () => {
    const blocks = parseMarkdown("Einkauf:\n\n- [ ] Milch\n- [x] Brot\n- [X] Käse\n- normal");
    const list = blocks[1] as Extract<Block, { type: "list" }>;
    expect(list.items.map((i) => [i.line, i.checked])).toEqual([
      [2, false],
      [3, true],
      [4, true],
      [5, null],
    ]);
    expect(text((list.items[0]!.children[0] as Extract<Block, { type: "paragraph" }>).children)).toBe("Milch");
  });

  it("hält Codeblöcke wörtlich und erkennt die Sprache", () => {
    const blocks = parseMarkdown("```TS\nconst a = '<b>';\n# kein Titel\n```\nnach");
    expect(blocks[0]).toEqual({ type: "code", lang: "ts", text: "const a = '<b>';\n# kein Titel", line: 0 });
    expect(blocks[1]).toMatchObject({ type: "paragraph", line: 4 });
  });

  it("nicht geschlossener Codeblock läuft bis zum Ende", () => {
    expect(parseMarkdown("~~~\nx\ny")).toEqual([{ type: "code", lang: "", text: "x\ny", line: 0 }]);
  });

  it("parst Zitate und Trennlinien", () => {
    const blocks = parseMarkdown("> Zitat\n> - [ ] in Zitat\n\n---\n***");
    expect(blocks.map((b) => b.type)).toEqual(["quote", "hr", "hr"]);
    const quote = blocks[0] as Extract<Block, { type: "quote" }>;
    expect(quote.children[1]).toMatchObject({ type: "list", items: [{ line: 1, checked: false }] });
  });

  it("Zeilenumbrüche im Absatz bleiben erhalten (auch bei CRLF)", () => {
    const [p] = parseMarkdown("eins\r\nzwei");
    expect(text((p as Extract<Block, { type: "paragraph" }>).children)).toBe("eins\nzwei");
  });
});

describe("parseInline", () => {
  it("Hervorhebungen, Code und Escapes", () => {
    expect(parseInline("**fett** und *kursiv* ~~weg~~ `a*b*`")).toEqual([
      { type: "strong", children: [{ type: "text", text: "fett" }] },
      { type: "text", text: " und " },
      { type: "em", children: [{ type: "text", text: "kursiv" }] },
      { type: "text", text: " " },
      { type: "del", children: [{ type: "text", text: "weg" }] },
      { type: "text", text: " " },
      { type: "code", text: "a*b*" },
    ]);
    expect(parseInline("\\*kein\\* snake_case_name 2 * 3")).toEqual([
      { type: "text", text: "*kein* snake_case_name 2 * 3" },
    ]);
  });

  it("Links und nackte URLs (mit Satzzeichen am Ende)", () => {
    expect(parseInline("[Doku](https://tauri.app/start)")).toEqual([
      { type: "link", href: "https://tauri.app/start", children: [{ type: "text", text: "Doku" }] },
    ]);
    const bare = parseInline("Siehe https://example.org/a_(b). Oder www.example.com!");
    expect(bare.filter((i) => i.type === "link").map((i) => (i as { href: string }).href)).toEqual([
      "https://example.org/a_(b)",
      "https://www.example.com/",
    ]);
    expect(text(bare)).toBe("Siehe https://example.org/a_(b). Oder www.example.com!");
    expect(parseInline("<mailto:a@b.de>")[0]).toMatchObject({ type: "link", href: "mailto:a@b.de" });
  });
});

describe("Sicherheit (XSS)", () => {
  it("lässt nur http, https und mailto zu", () => {
    expect(safeExternalUrl("https://a.de/x?y=1")).toBe("https://a.de/x?y=1");
    expect(safeExternalUrl("javascript:alert(1)")).toBeNull();
    expect(safeExternalUrl("JaVa\tScRiPt:alert(1)")).toBeNull();
    expect(safeExternalUrl(" data:text/html,<script>alert(1)</script>")).toBeNull();
    expect(safeExternalUrl("file:///etc/passwd")).toBeNull();
    expect(safeExternalUrl("vbscript:x")).toBeNull();
    expect(safeExternalUrl("/relativ")).toBeNull();
    expect(safeExternalUrl("http://")).toBeNull();
  });

  it("gefährliche Link-Ziele werden zu Text ohne href; HTML bleibt Text", () => {
    const blocks = parseMarkdown(
      "[klick](javascript:alert(1)) <img src=x onerror=alert(1)> <script>alert(1)</script>\n\n[x](data:text/html;base64,AAAA)",
    );
    expect(links(blocks)).toEqual([null, null]);
    const p = blocks[0] as Extract<Block, { type: "paragraph" }>;
    expect(text(p.children)).toContain("<img src=x onerror=alert(1)>");
    expect(p.children.some((i) => i.type === "text" && i.text.includes("<script>"))).toBe(true);
  });
});

describe("Checklisten umschalten", () => {
  const source = "# Liste\r\n- [ ] eins\r\n  - [x] zwei\r\n> 1. [ ] drei\r\n```\n- [ ] code\n```";

  it("schaltet genau die Zielzeile um und erhält Zeilenenden", () => {
    expect(toggleTaskAt(source, 1)).toBe(source.replace("- [ ] eins", "- [x] eins"));
    expect(toggleTaskAt(source, 2)).toBe(source.replace("- [x] zwei", "- [ ] zwei"));
    expect(toggleTaskAt(source, 3, true)).toBe(source.replace("1. [ ] drei", "1. [x] drei"));
  });

  it("ignoriert Zeilen ohne Checkbox", () => {
    expect(toggleTaskAt(source, 0)).toBeNull();
    expect(toggleTaskAt(source, 99)).toBeNull();
  });

  it("Klick im gerenderten Baum trifft die richtige Quellzeile", () => {
    const blocks = parseMarkdown(source);
    const list = blocks[1] as Extract<Block, { type: "list" }>;
    const nested = list.items[0]!.children[1] as Extract<Block, { type: "list" }>;
    const toggled = toggleTaskAt(source, nested.items[0]!.line)!;
    expect(toggled).toContain("  - [ ] zwei");
  });

  it("zählt Checklisten außerhalb von Code", () => {
    expect(countTasks(source)).toEqual({ done: 1, total: 3 });
  });
});
