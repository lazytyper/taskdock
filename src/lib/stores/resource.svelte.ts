import type { DomainEntity } from "../bindings";
import { errorMessage, isTauri } from "../ipc/client";
import { onDomainChanged } from "../ipc/events";

/**
 * Lädt asynchrone Backend-Daten und lädt sie bei passenden `domain:changed`-Events neu.
 * Nutzung in Komponenten: `const r = new Resource(loader, ["task"]); $effect(() => r.start());`
 */
export class Resource<T> {
  data = $state<T | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  readonly backendAvailable = isTauri();

  #loader: () => Promise<T>;
  #entities: DomainEntity[];
  #seq = 0;

  constructor(loader: () => Promise<T>, entities: DomainEntity[] = []) {
    this.#loader = loader;
    this.#entities = entities;
  }

  start(): () => void {
    void this.reload();
    return onDomainChanged(this.#entities, () => void this.reload());
  }

  async reload(): Promise<void> {
    if (!this.backendAvailable) return;
    const seq = ++this.#seq;
    this.loading = true;
    try {
      const data = await this.#loader();
      if (seq === this.#seq) {
        this.data = data;
        this.error = null;
      }
    } catch (err) {
      if (seq === this.#seq) this.error = errorMessage(err);
    } finally {
      if (seq === this.#seq) this.loading = false;
    }
  }
}
