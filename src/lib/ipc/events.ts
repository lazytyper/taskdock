import { events, type DomainChanged, type DomainEntity } from "../bindings";
import { isTauri } from "./client";

/**
 * Abonniert `domain:changed` für die angegebenen Entitäten. Gibt eine
 * Abmeldefunktion zurück (auch außerhalb von Tauri sicher aufrufbar).
 */
export function onDomainChanged(
  entities: DomainEntity[],
  handler: (payload: DomainChanged) => void,
): () => void {
  if (!isTauri()) return () => {};
  let unlisten: (() => void) | null = null;
  let disposed = false;
  void events.domainChanged
    .listen((event) => {
      if (entities.includes(event.payload.entity)) handler(event.payload);
    })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
  return () => {
    disposed = true;
    unlisten?.();
  };
}
