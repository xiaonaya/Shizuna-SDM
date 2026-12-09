export type SoundKind = "complete" | "error";

let context: AudioContext | null = null;
const buffers = new Map<SoundKind, AudioBuffer>();
const fallback = new Map<SoundKind, HTMLAudioElement>();
let unlocked = false;

function pathFor(kind: SoundKind) {
  return kind === "complete" ? "/sounds/complete.wav" : "/sounds/error.wav";
}

function ensureContext(): AudioContext | null {
  if (typeof window === "undefined") return null;
  if (!context) {
    const Ctor =
      window.AudioContext ??
      (window as unknown as { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext;
    if (!Ctor) return null;
    context = new Ctor();
  }
  return context;
}

export function unlockAudio() {
  if (unlocked) return;
  const ctx = ensureContext();
  if (!ctx) return;
  void ctx.resume().catch(() => {});
  unlocked = true;
  void preloadSounds();
}

export async function preloadSounds() {
  const ctx = ensureContext();
  if (!ctx) return;
  await Promise.all(
    (["complete", "error"] as SoundKind[]).map(async (kind) => {
      if (buffers.has(kind)) return;
      try {
        const response = await fetch(pathFor(kind), { cache: "force-cache" });
        if (!response.ok) return;
        const array = await response.arrayBuffer();
        const buffer = await ctx.decodeAudioData(array);
        buffers.set(kind, buffer);
      } catch (err) {
        console.warn("[sdm] sound decode failed", kind, err);
      }
    }),
  );
}

export async function playSound(kind: SoundKind, volume = 70) {
  if (volume <= 0) return;
  const ctx = ensureContext();
  if (ctx) {
    try {
      if (ctx.state === "suspended") await ctx.resume();
      if (ctx.state === "running") {
        if (!buffers.has(kind)) await preloadSounds();
        const buffer = buffers.get(kind);
        if (buffer) {
          const source = ctx.createBufferSource();
          const gain = ctx.createGain();
          gain.gain.value = Math.min(1, volume / 100) * 0.9;
          source.buffer = buffer;
          source.connect(gain).connect(ctx.destination);
          source.start();
          return;
        }
      }
    } catch (err) {
      console.warn("[sdm] web audio playback failed", err);
    }
  }
  // Last resort: HTMLAudioElement (still self-hosted, no network).
  try {
    let audio = fallback.get(kind);
    if (!audio) {
      audio = new Audio(pathFor(kind));
      audio.preload = "auto";
      fallback.set(kind, audio);
    }
    audio.volume = Math.min(1, volume / 100);
    audio.currentTime = 0;
    await audio.play();
  } catch (err) {
    console.warn("[sdm] audio playback unavailable", err);
  }
}
