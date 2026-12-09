/**
 * Generate the two self-hosted notification chimes.
 * Run: node scripts/gen-sounds.mjs
 */
import fs from "node:fs";
import path from "node:path";

const RATE = 44100;

function wav(samples) {
  const data = Buffer.alloc(samples.length * 2);
  for (let i = 0; i < samples.length; i++) {
    const v = Math.max(-1, Math.min(1, samples[i]));
    data.writeInt16LE(Math.round(v * 32767), i * 2);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVE", 8);
  header.write("fmt ", 12);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(RATE, 24);
  header.writeUInt32LE(RATE * 2, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

function notes(list, totalSeconds, gain = 0.35) {
  const out = new Float32Array(Math.floor(RATE * totalSeconds));
  let offset = 0;
  for (const note of list) {
    const length = Math.floor(RATE * note.duration);
    for (let i = 0; i < length; i++) {
      const t = i / RATE;
      const attack = Math.min(1, t / 0.012);
      const decay = Math.exp(-t * (note.decay ?? 7));
      const wave =
        Math.sin(2 * Math.PI * note.freq * t) * 0.75 +
        Math.sin(2 * Math.PI * note.freq * 2 * t) * 0.18 +
        Math.sin(2 * Math.PI * note.freq * 3 * t) * 0.07;
      const idx = offset + i;
      if (idx < out.length) out[idx] += wave * attack * decay * gain;
    }
    offset += length;
  }
  return out;
}

const complete = notes(
  [
    { freq: 1046.5, duration: 0.18, decay: 9 }, // C6
    { freq: 1318.5, duration: 0.34, decay: 6 }, // E6
  ],
  0.58,
  0.32,
);

const error = notes(
  [
    { freq: 220, duration: 0.16, decay: 10 },
    { freq: 146.8, duration: 0.3, decay: 7 },
  ],
  0.5,
  0.38,
);

const dir = path.join(process.cwd(), "public", "sounds");
fs.mkdirSync(dir, { recursive: true });
fs.writeFileSync(path.join(dir, "complete.wav"), wav(complete));
fs.writeFileSync(path.join(dir, "error.wav"), wav(error));
console.log("sounds written to public/sounds");
