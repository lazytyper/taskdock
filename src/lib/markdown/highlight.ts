/**
 * Minimaler, offline arbeitender Syntax-Tokenizer für Codeblöcke. Liefert nur
 * Text-Tokens mit Kategorie – das Rendern erfolgt als Textknoten (kein HTML).
 */
export type TokenKind =
  | "plain"
  | "comment"
  | "string"
  | "number"
  | "keyword"
  | "literal"
  | "type"
  | "func"
  | "tag"
  | "attr"
  | "variable";

export interface CodeToken {
  text: string;
  kind: TokenKind;
}

interface LangSpec {
  lineComments: string[];
  blockComments: [string, string][];
  /** Längere Quotes zuerst (`"""` vor `"`) */
  strings: string[];
  keywords: Set<string>;
  literals: Set<string>;
  types: Set<string>;
  caseInsensitive?: boolean;
  /** `#` zählt nur am Wortanfang als Kommentar (Shell) */
  hashNeedsBoundary?: boolean;
  shellVariables?: boolean;
  /** Schlüssel am Zeilenanfang, z. B. YAML `key:` oder TOML `key =` */
  keyPattern?: RegExp;
  capitalizedTypes?: boolean;
}

const words = (list: string): Set<string> => new Set(list.split(/\s+/).filter(Boolean));

const C_LIKE_LITERALS = words("true false null undefined nullptr NaN Infinity this self super None");

const JS_KEYWORDS = words(`
  async await break case catch class const continue debugger default delete do else enum export extends
  finally for from function if implements import in instanceof interface let new of package private protected
  public readonly return static switch throw try type typeof var void while with yield as satisfies keyof declare
  namespace abstract`);
const JS_TYPES = words("string number boolean any unknown never object symbol bigint void Promise Array Record Map Set");

const RUST_KEYWORDS = words(`
  as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut
  pub ref return static struct super trait type unsafe use where while macro_rules`);
const RUST_TYPES = words("i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str String Vec Option Result Box Self");
const RUST_LITERALS = words("true false self Self Some None Ok Err");

const PY_KEYWORDS = words(`
  and as assert async await break class continue def del elif else except finally for from global if import in
  is lambda nonlocal not or pass raise return try while with yield match case`);
const PY_LITERALS = words("True False None self cls");
const PY_TYPES = words("int float str bool list dict set tuple bytes object");

const SHELL_KEYWORDS = words(`
  if then else elif fi for in do done while until case esac function return local export readonly select time
  echo cd sudo set unset source alias exit`);

const SQL_KEYWORDS = words(`
  select from where and or not insert into values update set delete create table index view trigger drop alter
  add column primary key foreign references on join left right inner outer full cross group by order having
  limit offset as distinct union all case when then else end begin commit rollback transaction if exists
  default unique check constraint with recursive returning like glob between is in asc desc pragma virtual
  using without rowid strict`);
const SQL_LITERALS = words("null true false");
const SQL_TYPES = words("integer int text real blob numeric varchar char boolean date datetime timestamp");

const GO_KEYWORDS = words(`
  break case chan const continue default defer else fallthrough for func go goto if import interface map
  package range return select struct switch type var`);
const JAVA_C_KEYWORDS = words(`
  abstract break case catch class const continue default do else enum extends final finally for goto if
  implements import instanceof interface native new package private protected public return static struct
  switch synchronized throw throws try typedef union unsigned signed sizeof volatile while using namespace
  template typename virtual override fun val var when object data sealed func let guard extension protocol
  include define ifdef ifndef endif pragma`);
const JAVA_C_TYPES = words("int long short byte float double char void bool boolean auto string String size_t");

const JS: LangSpec = {
  lineComments: ["//"],
  blockComments: [["/*", "*/"]],
  strings: ["`", '"', "'"],
  keywords: JS_KEYWORDS,
  literals: C_LIKE_LITERALS,
  types: JS_TYPES,
  capitalizedTypes: true,
};

const SPECS: Record<string, LangSpec> = {
  js: JS,
  ts: JS,
  rust: {
    lineComments: ["//"],
    blockComments: [["/*", "*/"]],
    strings: ['"'],
    keywords: RUST_KEYWORDS,
    literals: RUST_LITERALS,
    types: RUST_TYPES,
    capitalizedTypes: true,
  },
  python: {
    lineComments: ["#"],
    blockComments: [],
    strings: ['"""', "'''", '"', "'"],
    keywords: PY_KEYWORDS,
    literals: PY_LITERALS,
    types: PY_TYPES,
    capitalizedTypes: true,
  },
  shell: {
    lineComments: ["#"],
    blockComments: [],
    strings: ['"', "'"],
    keywords: SHELL_KEYWORDS,
    literals: words("true false"),
    types: new Set(),
    hashNeedsBoundary: true,
    shellVariables: true,
  },
  sql: {
    lineComments: ["--"],
    blockComments: [["/*", "*/"]],
    strings: ["'", '"'],
    keywords: SQL_KEYWORDS,
    literals: SQL_LITERALS,
    types: SQL_TYPES,
    caseInsensitive: true,
  },
  json: {
    lineComments: [],
    blockComments: [],
    strings: ['"'],
    keywords: new Set(),
    literals: words("true false null"),
    types: new Set(),
  },
  css: {
    lineComments: [],
    blockComments: [["/*", "*/"]],
    strings: ['"', "'"],
    keywords: words("important media import supports keyframes font-face"),
    literals: new Set(),
    types: new Set(),
    keyPattern: /^[ \t]*[-\w]+(?=[ \t]*:)/,
  },
  go: {
    lineComments: ["//"],
    blockComments: [["/*", "*/"]],
    strings: ["`", '"', "'"],
    keywords: GO_KEYWORDS,
    literals: words("true false nil iota"),
    types: words("int int8 int16 int32 int64 uint uint8 uint16 uint32 uint64 float32 float64 string bool byte rune error any"),
    capitalizedTypes: true,
  },
  clike: {
    lineComments: ["//"],
    blockComments: [["/*", "*/"]],
    strings: ['"', "'"],
    keywords: JAVA_C_KEYWORDS,
    literals: C_LIKE_LITERALS,
    types: JAVA_C_TYPES,
    capitalizedTypes: true,
  },
  yaml: {
    lineComments: ["#"],
    blockComments: [],
    strings: ['"', "'"],
    keywords: new Set(),
    literals: words("true false null yes no on off"),
    types: new Set(),
    hashNeedsBoundary: true,
    keyPattern: /^[ \t]*(?:- )?[\w.-]+(?=[ \t]*:(?:\s|$))/,
  },
  toml: {
    lineComments: ["#", ";"],
    blockComments: [],
    strings: ['"""', "'''", '"', "'"],
    keywords: new Set(),
    literals: words("true false"),
    types: new Set(),
    keyPattern: /^[ \t]*(?:\[[^\]\n]*\]|[\w.-]+(?=[ \t]*=))/,
  },
};

const ALIASES: Record<string, string> = {
  javascript: "js",
  jsx: "js",
  mjs: "js",
  cjs: "js",
  typescript: "ts",
  tsx: "ts",
  svelte: "html",
  vue: "html",
  rs: "rust",
  py: "python",
  sh: "shell",
  bash: "shell",
  zsh: "shell",
  console: "shell",
  shellscript: "shell",
  sqlite: "sql",
  postgres: "sql",
  jsonc: "json",
  json5: "json",
  scss: "css",
  less: "css",
  golang: "go",
  c: "clike",
  h: "clike",
  cpp: "clike",
  "c++": "clike",
  cs: "clike",
  csharp: "clike",
  java: "clike",
  kotlin: "clike",
  kt: "clike",
  swift: "clike",
  php: "clike",
  yml: "yaml",
  ini: "toml",
  conf: "toml",
  xml: "html",
  svg: "html",
  htm: "html",
};

export function resolveLanguage(lang: string): string | null {
  const key = lang.trim().toLowerCase();
  const resolved = ALIASES[key] ?? key;
  return resolved === "html" || resolved in SPECS ? resolved : null;
}

class TokenSink {
  readonly tokens: CodeToken[] = [];

  push(text: string, kind: TokenKind): void {
    if (text === "") return;
    const last = this.tokens[this.tokens.length - 1];
    if (last && last.kind === kind) last.text += text;
    else this.tokens.push({ text, kind });
  }
}

const NUMBER = /^(?:0[xX][\da-fA-F_]+|0[bB][01_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?)/;
const IDENT = /^[A-Za-z_$][\w$]*/;

function scanString(code: string, start: number, quote: string): number {
  const multiline = quote.length === 3 || quote === "`";
  let i = start + quote.length;
  while (i < code.length) {
    if (code[i] === "\\") {
      i += 2;
      continue;
    }
    if (code.startsWith(quote, i)) return i + quote.length;
    if (!multiline && code[i] === "\n") return i;
    i++;
  }
  return code.length;
}

function tokenizeGeneric(code: string, spec: LangSpec): CodeToken[] {
  const sink = new TokenSink();
  let i = 0;
  let lineStart = true;
  outer: while (i < code.length) {
    const ch = code[i]!;

    if (lineStart && spec.keyPattern) {
      const key = spec.keyPattern.exec(code.slice(i));
      if (key && key[0].trim() !== "") {
        const lead = /^[ \t]*(?:- )?/.exec(key[0])![0];
        sink.push(lead, "plain");
        sink.push(key[0].slice(lead.length), key[0].trimStart().startsWith("[") ? "tag" : "attr");
        i += key[0].length;
        lineStart = false;
        continue;
      }
    }
    lineStart = ch === "\n";

    for (const [open, close] of spec.blockComments) {
      if (code.startsWith(open, i)) {
        const end = code.indexOf(close, i + open.length);
        const stop = end === -1 ? code.length : end + close.length;
        sink.push(code.slice(i, stop), "comment");
        i = stop;
        continue outer;
      }
    }
    for (const marker of spec.lineComments) {
      if (code.startsWith(marker, i) && (!spec.hashNeedsBoundary || i === 0 || /\s/.test(code[i - 1]!))) {
        const end = code.indexOf("\n", i);
        const stop = end === -1 ? code.length : end;
        sink.push(code.slice(i, stop), "comment");
        i = stop;
        continue outer;
      }
    }
    for (const quote of spec.strings) {
      if (code.startsWith(quote, i)) {
        const stop = scanString(code, i, quote);
        sink.push(code.slice(i, stop), "string");
        i = stop;
        continue outer;
      }
    }

    const rest = code.slice(i);
    const prev = code[i - 1];
    const atWordStart = prev === undefined || !/[\w$]/.test(prev);

    if (spec.shellVariables && ch === "$") {
      const variable = /^\$(?:\{[^}\n]*\}|[\w@#?*!-]+)/.exec(rest);
      if (variable) {
        sink.push(variable[0], "variable");
        i += variable[0].length;
        continue;
      }
    }

    if (atWordStart && /\d/.test(ch)) {
      const num = NUMBER.exec(rest);
      if (num) {
        sink.push(num[0], "number");
        i += num[0].length;
        continue;
      }
    }

    if (atWordStart) {
      const ident = IDENT.exec(rest);
      if (ident) {
        const word = ident[0];
        const lookup = spec.caseInsensitive ? word.toLowerCase() : word;
        let kind: TokenKind = "plain";
        if (spec.keywords.has(lookup)) kind = "keyword";
        else if (spec.literals.has(lookup)) kind = "literal";
        else if (spec.types.has(lookup)) kind = "type";
        else if (/^\s*\(/.test(code.slice(i + word.length))) kind = "func";
        else if (spec.capitalizedTypes && /^[A-Z][a-z0-9]/.test(word)) kind = "type";
        sink.push(word, kind);
        i += word.length;
        continue;
      }
    }

    sink.push(ch, "plain");
    i++;
  }
  return sink.tokens;
}

function tokenizeMarkup(code: string): CodeToken[] {
  const sink = new TokenSink();
  let i = 0;
  while (i < code.length) {
    if (code.startsWith("<!--", i)) {
      const end = code.indexOf("-->", i + 4);
      const stop = end === -1 ? code.length : end + 3;
      sink.push(code.slice(i, stop), "comment");
      i = stop;
      continue;
    }
    const tag = /^<\/?[A-Za-z][\w:.-]*/.exec(code.slice(i));
    if (tag) {
      sink.push(tag[0], "tag");
      i += tag[0].length;
      while (i < code.length && code[i] !== ">" && code[i] !== "<") {
        const rest = code.slice(i);
        const attr = /^[^\s=>/"']+/.exec(rest);
        const str = /^("[^"]*"?|'[^']*'?)/.exec(rest);
        if (str) {
          sink.push(str[0], "string");
          i += str[0].length;
        } else if (attr) {
          sink.push(attr[0], "attr");
          i += attr[0].length;
        } else {
          sink.push(code[i]!, "plain");
          i++;
        }
      }
      if (code[i] === ">") {
        sink.push(">", "tag");
        i++;
      }
      continue;
    }
    sink.push(code[i]!, "plain");
    i++;
  }
  return sink.tokens;
}

/** Zerlegt Code in Tokens; unbekannte Sprachen ergeben ein einziges `plain`-Token. */
export function highlightCode(code: string, lang: string): CodeToken[] {
  const resolved = resolveLanguage(lang);
  if (resolved === null) return code === "" ? [] : [{ text: code, kind: "plain" }];
  if (resolved === "html") return tokenizeMarkup(code);
  return tokenizeGeneric(code, SPECS[resolved]!);
}
