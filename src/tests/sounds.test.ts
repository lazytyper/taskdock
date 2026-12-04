import { afterEach, describe, expect, it, vi } from "vitest";
import {
  __resetSoundsForTests,
  isSoundMuted,
  playReminderTone,
  setSoundMuted,
} from "../lib/utils/sounds";

class FakeOscillator {
  type = "sine";
  frequency = { value: 0 };
  connect = vi.fn();
  start = vi.fn();
  stop = vi.fn();
}

class FakeGain {
  gain = {
    value: 1,
    setValueAtTime: vi.fn(),
    exponentialRampToValueAtTime: vi.fn(),
  };
  connect = vi.fn();
}

class FakeBufferSource {
  buffer: AudioBuffer | null = null;
  connect = vi.fn();
  start = vi.fn();
}

class FakeAudioContext {
  state: AudioContextState = "running";
  currentTime = 0;
  destination = {} as AudioDestinationNode;
  createOscillator = vi.fn(() => new FakeOscillator());
  createGain = vi.fn(() => new FakeGain());
  createBufferSource = vi.fn(() => new FakeBufferSource());
  decodeAudioData = vi.fn(async () => ({ duration: 0.4 }) as AudioBuffer);
  resume = vi.fn(async () => {
    this.state = "running";
  });
  close = vi.fn(async () => {
    this.state = "closed";
  });
}

describe("sounds", () => {
  afterEach(() => {
    __resetSoundsForTests();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("respektiert Mute und spielt sonst über Web Audio", async () => {
    const ctx = new FakeAudioContext();
    vi.stubGlobal(
      "AudioContext",
      vi.fn(function AudioContext() {
        return ctx;
      }),
    );
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        arrayBuffer: async () => new ArrayBuffer(8),
      })),
    );

    setSoundMuted(true);
    expect(isSoundMuted()).toBe(true);
    await playReminderTone();
    expect(ctx.createBufferSource).not.toHaveBeenCalled();

    setSoundMuted(false);
    await playReminderTone();
    expect(ctx.createBufferSource).toHaveBeenCalled();
    expect(ctx.createBufferSource.mock.results[0]?.value.start).toHaveBeenCalled();
  });

  it("fällt auf Oszillator zurück wenn Decode fehlschlägt", async () => {
    const ctx = new FakeAudioContext();
    ctx.decodeAudioData = vi.fn(async () => {
      throw new Error("decode failed");
    });
    vi.stubGlobal(
      "AudioContext",
      vi.fn(function AudioContext() {
        return ctx;
      }),
    );
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        arrayBuffer: async () => new ArrayBuffer(8),
      })),
    );

    await playReminderTone();
    expect(ctx.createOscillator).toHaveBeenCalled();
  });
});
