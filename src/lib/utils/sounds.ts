import reminderUrl from "../assets/sounds/reminder.wav";

/** Optional hooks for tests (Web Audio / HTMLAudio). */
export interface SoundPlayback {
  playReminderTone(): Promise<void>;
}

let muted = false;
let sharedCtx: AudioContext | null = null;
let decoded: AudioBuffer | null = null;
let decodePromise: Promise<AudioBuffer | null> | null = null;

/** Global mute for reminder tones (independent of persisted settings until sync). */
export function setSoundMuted(next: boolean): void {
  muted = next;
}

export function isSoundMuted(): boolean {
  return muted;
}

function getCtx(): AudioContext | null {
  const g = globalThis as typeof globalThis & {
    AudioContext?: typeof AudioContext;
    webkitAudioContext?: typeof AudioContext;
  };
  const AC = g.AudioContext ?? g.webkitAudioContext;
  if (!AC) return null;
  if (!sharedCtx || sharedCtx.state === "closed") {
    sharedCtx = new AC();
  }
  return sharedCtx;
}

async function loadBuffer(ctx: AudioContext): Promise<AudioBuffer | null> {
  if (decoded) return decoded;
  if (!decodePromise) {
    decodePromise = (async () => {
      try {
        const res = await fetch(reminderUrl);
        const raw = await res.arrayBuffer();
        decoded = await ctx.decodeAudioData(raw.slice(0));
        return decoded;
      } catch {
        decoded = null;
        return null;
      }
    })();
  }
  return decodePromise;
}

/** Kurzer gebündelter Erinnerungston (Web Audio). Fehler werden still ignoriert. */
export async function playReminderTone(): Promise<void> {
  if (muted) return;
  const ctx = getCtx();
  if (!ctx) return;
  try {
    if (ctx.state === "suspended") await ctx.resume();
    const buffer = await loadBuffer(ctx);
    if (!buffer) {
      await playOscillatorFallback(ctx);
      return;
    }
    const src = ctx.createBufferSource();
    const gain = ctx.createGain();
    gain.gain.value = 0.85;
    src.buffer = buffer;
    src.connect(gain);
    gain.connect(ctx.destination);
    src.start(0);
  } catch {
    // Autoplay-Policy / fehlender Kontext: Reminder-Banner bleibt trotzdem sichtbar.
  }
}

/** Fallback ohne WAV-Datei: zwei kurze Sinustöne. */
async function playOscillatorFallback(ctx: AudioContext): Promise<void> {
  const now = ctx.currentTime;
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.exponentialRampToValueAtTime(0.22, now + 0.01);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.35);
  gain.connect(ctx.destination);

  for (const [freq, offset] of [
    [880, 0],
    [1174.66, 0.12],
  ] as const) {
    const osc = ctx.createOscillator();
    osc.type = "sine";
    osc.frequency.value = freq;
    osc.connect(gain);
    osc.start(now + offset);
    osc.stop(now + offset + 0.22);
  }
}

/** Test-Hilfen: Cache und Kontext zurücksetzen. */
export function __resetSoundsForTests(): void {
  muted = false;
  decoded = null;
  decodePromise = null;
  if (sharedCtx && sharedCtx.state !== "closed") {
    void sharedCtx.close();
  }
  sharedCtx = null;
}
