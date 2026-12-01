import { openUrl } from "@tauri-apps/plugin-opener";
import { safeExternalUrl } from "../markdown/url";
import { isTauri } from "./client";

/**
 * Öffnet http(s)-/mailto-Links im Systembrowser bzw. Mailprogramm. Andere Ziele
 * werden ignoriert; die Capability erlaubt ohnehin nur diese Schemata.
 */
export async function openExternal(href: string): Promise<void> {
  const url = safeExternalUrl(href);
  if (url === null) return;
  if (isTauri()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
