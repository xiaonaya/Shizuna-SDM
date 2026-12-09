import zlib from 'node:zlib';
import fs from 'node:fs';
import path from 'node:path';

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
function encodePNG(w, h, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    rgba.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([sig, chunk('IHDR', ihdr), chunk('IDAT', idat), chunk('IEND', Buffer.alloc(0))]);
}

function mix(a, b, t) { return a + (b - a) * t; }
function rrCoverage(px, py, x0, y0, x1, y1, r) {
  // signed distance to rounded rect (negative inside)
  const cx = Math.max(x0 + r, Math.min(px, x1 - r));
  const cy = Math.max(y0 + r, Math.min(py, y1 - r));
  const dx = px - cx, dy = py - cy;
  const d = Math.sqrt(dx * dx + dy * dy) - r;
  return d;
}

function render(size, SS = 4) {
  const S = size * SS;
  const buf = new Float32Array(S * S * 4); // premultiplied? keep straight alpha compositing
  const put = (x, y, [r, g, b, a]) => {
    if (x < 0 || y < 0 || x >= S || y >= S) return;
    const i = (y * S + x) * 4;
    const sa = a;
    const da = buf[i + 3];
    const oa = sa + da * (1 - sa);
    if (oa <= 0) return;
    buf[i] = (r * sa + buf[i] * da * (1 - sa)) / oa;
    buf[i + 1] = (g * sa + buf[i + 1] * da * (1 - sa)) / oa;
    buf[i + 2] = (b * sa + buf[i + 2] * da * (1 - sa)) / oa;
    buf[i + 3] = oa;
  };
  const fillRound = (x0, y0, x1, y1, r, color, feather = 1) => {
    for (let y = Math.floor(y0 - r); y <= Math.ceil(y1 + r); y++) {
      for (let x = Math.floor(x0 - r); x <= Math.ceil(x1 + r); x++) {
        const d = rrCoverage(x + 0.5, y + 0.5, x0, y0, x1, y1, r);
        const cov = Math.max(0, Math.min(1, 0.5 - d / feather));
        if (cov > 0) put(x, y, [color[0], color[1], color[2], color[3] * cov]);
      }
    }
  };

  const pad = Math.round(S * 0.10);
  const radius = Math.round(S * 0.24);
  // border
  fillRound(pad, pad, S - pad, S - pad, radius, [0.27, 0.76, 0.81, 0.55]);
  const b = Math.max(1, Math.round(S * 0.012));
  fillRound(pad + b, pad + b, S - pad - b, S - pad - b, radius - b, [0, 0, 0, 1]);

  // vertical gradient background inside
  for (let y = pad + b; y < S - pad - b; y++) {
    const t = (y - (pad + b)) / (S - 2 * (pad + b));
    const r = mix(0.078, 0.043, t), g = mix(0.165, 0.102, t), bl = mix(0.180, 0.110, t);
    for (let x = pad + b; x < S - pad - b; x++) {
      const d = rrCoverage(x + 0.5, y + 0.5, pad + b, pad + b, S - pad - b, S - pad - b, radius - b);
      const cov = Math.max(0, Math.min(1, 0.5 - d));
      if (cov > 0) put(x, y, [r, g, bl, cov]);
    }
  }

  const lw = S * 0.055;
  const cy1 = S * 0.40, cy2 = S * 0.53, cy3 = S * 0.66;
  const cx = S * 0.50;
  // three water lines, centered, decreasing width
  const lines = [
    { cy: cy1, half: S * 0.21, color: [0.62, 0.90, 0.85, 1.0] },
    { cy: cy2, half: S * 0.16, color: [0.27, 0.76, 0.81, 1.0] },
    { cy: cy3, half: S * 0.10, color: [0.18, 0.56, 0.61, 1.0] },
  ];
  for (const ln of lines) {
    fillRound(cx - ln.half, ln.cy - lw / 2, cx + ln.half, ln.cy + lw / 2, lw / 2, ln.color, SS);
  }

  // downsample SSxSS
  const out = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let sy = 0; sy < SS; sy++) {
        for (let sx = 0; sx < SS; sx++) {
          const i = ((y * SS + sy) * S + (x * SS + sx)) * 4;
          const al = buf[i + 3];
          r += buf[i] * al; g += buf[i + 1] * al; b += buf[i + 2] * al; a += al;
        }
      }
      const o = (y * size + x) * 4;
      if (a > 0) { out[o] = Math.round(255 * r / a); out[o + 1] = Math.round(255 * g / a); out[o + 2] = Math.round(255 * b / a); }
      out[o + 3] = Math.round((a / (SS * SS)) * 255);
    }
  }
  return encodePNG(size, size, out);
}

const targets = [
  ['edge-extension/icons/16.png', 16],
  ['edge-extension/icons/32.png', 32],
  ['edge-extension/icons/48.png', 48],
  ['edge-extension/icons/128.png', 128],
  ['design/logo-1024.png', 1024],
];
for (const [file, size] of targets) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, render(size, size <= 32 ? 6 : 4));
  console.log('wrote', file, size);
}
