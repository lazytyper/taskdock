export type SaveState = "idle" | "pending" | "saving" | "saved" | "error";

export interface AutosaveOptions<P extends object> {
  /** Ruhezeit nach der letzten Änderung, bevor gespeichert wird */
  delayMs: number;
  save: (patch: P) => Promise<void>;
  /** Wartezeiten zwischen automatischen Wiederholungen nach Fehlern; die letzte gilt danach dauerhaft. */
  retryDelaysMs?: number[];
  onStateChange?: (state: SaveState, error: unknown) => void;
}

/**
 * Debounced Autosave für Teil-Patches eines Datensatzes.
 *
 * - Änderungen werden zusammengeführt (spätere Felder gewinnen) und nach `delayMs`
 *   Ruhe gespeichert.
 * - Es läuft höchstens ein Speichervorgang gleichzeitig; Änderungen während eines
 *   laufenden Speicherns werden danach gespeichert (keine Überholvorgänge).
 * - Fehlgeschlagene Patches gehen nicht verloren: sie werden unter neuere
 *   Änderungen gemischt und automatisch erneut versucht.
 * - `flush()` speichert sofort und wartet, bis alles geschrieben ist.
 */
export class Autosave<P extends object> {
  #pending: P | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #inFlight: Promise<void> | null = null;
  #failures = 0;
  #disposed = false;
  #state: SaveState = "idle";
  #error: unknown = null;
  readonly #options: AutosaveOptions<P>;

  constructor(options: AutosaveOptions<P>) {
    this.#options = options;
  }

  get state(): SaveState {
    return this.#state;
  }

  get error(): unknown {
    return this.#error;
  }

  /** Gibt es noch nicht (erfolgreich) gespeicherte Änderungen? */
  get dirty(): boolean {
    return this.#pending !== null || this.#inFlight !== null;
  }

  schedule(patch: P): void {
    if (this.#disposed) return;
    this.#pending = { ...(this.#pending ?? ({} as P)), ...patch };
    if (this.#state !== "saving") this.#setState("pending");
    this.#arm(this.#options.delayMs);
  }

  /** Speichert ausstehende Änderungen sofort; löst auf, wenn alles gespeichert ist oder ein Fehler auftrat. */
  async flush(): Promise<void> {
    this.#clearTimer();
    while (this.#inFlight || this.#pending) {
      if (this.#inFlight) {
        await this.#inFlight;
        continue;
      }
      const before = this.#failures;
      await this.#run();
      if (this.#failures > before) return;
    }
  }

  /** Speichert ausstehende Änderungen und nimmt danach keine neuen mehr an. */
  async dispose(): Promise<void> {
    await this.flush();
    this.#disposed = true;
    this.#clearTimer();
  }

  #arm(delay: number): void {
    this.#clearTimer();
    this.#timer = setTimeout(() => {
      this.#timer = null;
      void this.#run();
    }, delay);
  }

  #clearTimer(): void {
    if (this.#timer !== null) {
      clearTimeout(this.#timer);
      this.#timer = null;
    }
  }

  #run(): Promise<void> {
    if (this.#inFlight) return this.#inFlight;
    const patch = this.#pending;
    if (patch === null) return Promise.resolve();
    this.#pending = null;
    this.#setState("saving");
    this.#inFlight = this.#options
      .save(patch)
      .then(
        () => {
          this.#failures = 0;
          this.#error = null;
          if (this.#pending === null) {
            this.#setState("saved");
          } else {
            this.#setState("pending");
            if (this.#timer === null) this.#arm(0);
          }
        },
        (err: unknown) => {
          this.#failures++;
          this.#error = err;
          this.#pending = { ...patch, ...(this.#pending ?? ({} as P)) };
          this.#setState("error");
          if (!this.#disposed) {
            const delays = this.#options.retryDelaysMs ?? [1000, 3000, 10000];
            this.#arm(delays[Math.min(this.#failures - 1, delays.length - 1)] ?? 10000);
          }
        },
      )
      .finally(() => {
        this.#inFlight = null;
      });
    return this.#inFlight;
  }

  #setState(state: SaveState): void {
    this.#state = state;
    this.#options.onStateChange?.(state, this.#error);
  }
}
