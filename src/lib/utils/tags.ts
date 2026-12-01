const MAX_TAG_CHARS = 60;

/**
 * Normalisiert eine Tag-Eingabe wie das Backend (`taxonomy_repo::normalize_tag_name`):
 * führende `#` entfallen, Leerzeichen werden zu `-`. `null` bei ungültiger Eingabe.
 */
export function normalizeTag(raw: string): string | null {
  const name = raw.trim().replace(/^#+/, "").trim().split(/\s+/).filter(Boolean).join("-");
  if (name === "" || [...name].length > MAX_TAG_CHARS) return null;
  return /^[\p{L}\p{N}_-]+$/u.test(name) ? name : null;
}
