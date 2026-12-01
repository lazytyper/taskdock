const ALLOWED_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

/**
 * Gibt eine normalisierte, im Systembrowser öffnbare URL zurück – oder `null`.
 * Erlaubt sind nur `http:`, `https:` und `mailto:`; `www.…` wird zu `https://www.…`.
 * Relative Ziele, `javascript:`, `data:`, `file:` usw. werden verworfen.
 */
export function safeExternalUrl(raw: string): string | null {
  // Steuerzeichen und Whitespace entfernen (Browser ignorieren sie im Schema, z. B. "java\tscript:").
  // eslint-disable-next-line no-control-regex
  let candidate = raw.replace(/[\u0000-\u0020\u007f-\u009f]/g, "");
  if (candidate === "") return null;
  if (/^www\./i.test(candidate)) candidate = `https://${candidate}`;
  let url: URL;
  try {
    url = new URL(candidate);
  } catch {
    return null;
  }
  if (!ALLOWED_PROTOCOLS.has(url.protocol)) return null;
  if (url.protocol !== "mailto:" && url.hostname === "") return null;
  return url.href;
}
