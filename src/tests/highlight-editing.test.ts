import { describe, expect, it } from "vitest";
import { continueList, indentListLines } from "../lib/markdown/editing";
import { highlightCode, resolveLanguage } from "../lib/markdown/highlight";

const kinds = (code: string, lang: string) =>
  highlightCode(code, lang)
    .filter((t) => t.kind !== "plain")
    .map((t) => `${t.kind}:${t.text}`);

describe("highlightCode", () => {
  it("TypeScript: Schlüsselwörter, Strings, Kommentare, Zahlen, Funktionen", () => {
    expect(kinds("const x = 'a'; // hi\nfoo(42)", "ts")).toEqual([
      "keyword:const",
      "string:'a'",
      "comment:// hi",
      "func:foo",
      "number:42",
    ]);
  });

  it("Rust und Python", () => {
    expect(kinds("fn main() -> Option<u8> { None }", "rust")).toEqual([
      "keyword:fn",
      "func:main",
      "type:Option",
      "type:u8",
      "literal:None",
    ]);
    expect(kinds('def f():\n    """doc"""  # c', "py")).toEqual([
      "keyword:def",
      "func:f",
      'string:"""doc"""',
      "comment:# c",
    ]);
  });

  it("SQL ist case-insensitive, Shell erkennt Variablen und #-Kommentare nur am Wortanfang", () => {
    expect(kinds("SELECT id FROM t -- x", "sql")).toEqual(["keyword:SELECT", "keyword:FROM", "comment:-- x"]);
    expect(kinds("echo $HOME a#b # c", "bash")).toEqual(["keyword:echo", "variable:$HOME", "comment:# c"]);
  });

  it("Markup, YAML und unbekannte Sprachen", () => {
    expect(kinds('<a href="x">t</a>', "html")).toEqual(["tag:<a", "attr:href", 'string:"x"', "tag:>", "tag:</a>"]);
    expect(kinds("name: wert # k", "yml")).toEqual(["attr:name", "comment:# k"]);
    expect(highlightCode("<script>", "brainfuck")).toEqual([{ text: "<script>", kind: "plain" }]);
    expect(resolveLanguage("TSX")).toBe("ts");
    expect(resolveLanguage("")).toBeNull();
  });

  it("verliert keine Zeichen", () => {
    const code = "let s = `a${b}`; /* x */ 0x1F + 1.5e3\n'unterminated";
    expect(highlightCode(code, "js").map((t) => t.text).join("")).toBe(code);
  });
});

describe("continueList", () => {
  it("setzt Aufzählung, Nummerierung und Checklisten fort", () => {
    expect(continueList("- a", 3, 3)).toEqual({ value: "- a\n- ", selectionStart: 6, selectionEnd: 6 });
    expect(continueList("  9. a", 6, 6)?.value).toBe("  9. a\n  10. ");
    expect(continueList("- [x] erledigt", 14, 14)?.value).toBe("- [x] erledigt\n- [ ] ");
  });

  it("beendet die Liste bei leerem Punkt und ignoriert Nicht-Listen", () => {
    expect(continueList("- a\n- [ ] ", 10, 10)).toEqual({ value: "- a\n", selectionStart: 4, selectionEnd: 4 });
    expect(continueList("Text", 4, 4)).toBeNull();
    expect(continueList("- a", 1, 1)).toBeNull();
  });
});

describe("indentListLines", () => {
  it("rückt Listenzeilen ein und aus", () => {
    expect(indentListLines("- a\n- b", 0, 7, false)).toEqual({ value: "  - a\n  - b", selectionStart: 2, selectionEnd: 11 });
    expect(indentListLines("  - a", 4, 4, true)).toEqual({ value: "- a", selectionStart: 2, selectionEnd: 2 });
  });

  it("lässt Tab außerhalb von Listen in Ruhe", () => {
    expect(indentListLines("Text", 0, 0, false)).toBeNull();
  });
});
