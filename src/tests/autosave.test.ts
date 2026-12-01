import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Autosave, type SaveState } from "../lib/utils/autosave";

type Patch = { title?: string; content?: string };

function deferred() {
  let resolve!: () => void;
  let reject!: (err: unknown) => void;
  const promise = new Promise<void>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("Autosave", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("entprellt und führt Patches zusammen", async () => {
    const save = vi.fn<(p: Patch) => Promise<void>>().mockResolvedValue(undefined);
    const states: SaveState[] = [];
    const a = new Autosave<Patch>({ delayMs: 400, save, onStateChange: (s) => states.push(s) });
    a.schedule({ title: "A" });
    await vi.advanceTimersByTimeAsync(300);
    a.schedule({ content: "x" });
    await vi.advanceTimersByTimeAsync(300);
    expect(save).not.toHaveBeenCalled();
    a.schedule({ content: "xy" });
    await vi.advanceTimersByTimeAsync(400);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith({ title: "A", content: "xy" });
    expect(a.state).toBe("saved");
    expect(a.dirty).toBe(false);
    expect(states).toEqual(["pending", "pending", "pending", "saving", "saved"]);
  });

  it("serialisiert: Änderungen während des Speicherns werden danach gespeichert", async () => {
    const first = deferred();
    const save = vi
      .fn<(p: Patch) => Promise<void>>()
      .mockImplementationOnce(() => first.promise)
      .mockResolvedValue(undefined);
    const a = new Autosave<Patch>({ delayMs: 100, save });
    a.schedule({ content: "1" });
    await vi.advanceTimersByTimeAsync(100);
    a.schedule({ content: "12" });
    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledTimes(1);
    first.resolve();
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(100);
    expect(save).toHaveBeenCalledTimes(2);
    expect(save).toHaveBeenLastCalledWith({ content: "12" });
  });

  it("verliert bei Fehlern nichts und versucht es erneut", async () => {
    const save = vi
      .fn<(p: Patch) => Promise<void>>()
      .mockRejectedValueOnce(new Error("DB gesperrt"))
      .mockResolvedValue(undefined);
    const a = new Autosave<Patch>({ delayMs: 100, save, retryDelaysMs: [1000] });
    a.schedule({ title: "T", content: "alt" });
    await vi.advanceTimersByTimeAsync(100);
    expect(a.state).toBe("error");
    expect(a.dirty).toBe(true);
    a.schedule({ content: "neu" });
    await vi.advanceTimersByTimeAsync(100);
    expect(save).toHaveBeenCalledTimes(2);
    expect(save).toHaveBeenLastCalledWith({ title: "T", content: "neu" });
    expect(a.state).toBe("saved");
  });

  it("flush speichert sofort und wartet auf laufende Vorgänge", async () => {
    const save = vi.fn<(p: Patch) => Promise<void>>().mockResolvedValue(undefined);
    const a = new Autosave<Patch>({ delayMs: 10_000, save });
    a.schedule({ content: "a" });
    await a.flush();
    expect(save).toHaveBeenCalledWith({ content: "a" });
    expect(a.dirty).toBe(false);
    await a.flush();
    expect(save).toHaveBeenCalledTimes(1);
  });

  it("flush kehrt nach einem Fehler zurück, ohne den Patch zu verwerfen", async () => {
    const save = vi.fn<(p: Patch) => Promise<void>>().mockRejectedValue(new Error("x"));
    const a = new Autosave<Patch>({ delayMs: 100, save });
    a.schedule({ content: "a" });
    await a.flush();
    expect(a.state).toBe("error");
    expect(a.dirty).toBe(true);
  });

  it("dispose speichert ausstehende Änderungen und ignoriert danach neue", async () => {
    const save = vi.fn<(p: Patch) => Promise<void>>().mockResolvedValue(undefined);
    const a = new Autosave<Patch>({ delayMs: 400, save });
    a.schedule({ content: "zuletzt" });
    await a.dispose();
    a.schedule({ content: "zu spät" });
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith({ content: "zuletzt" });
  });
});
