import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Generates the Vantage "Aperture V" brand icons as real PNG + ICO files
 * without external dependencies. Deterministic: same input -> same bytes.
 */

const here = dirname(fileURLToPath(import.meta.url));
const iconDir = join(here, "..", "src-tauri", "icons");
mkdirSync(iconDir, { recursive: true });

const PALETTE = {
  top: [23, 28, 40],
  bottom: [10, 12, 16],
  mark: [242, 245, 250],
  accent: [76, 141, 255],
};

const V_POLY = [
  [3.5, 5],
  [7.2, 5],
  [12, 16.4],
  [16.8, 5],
  [20.5, 5],
  [13.6, 20.5],
  [10.4, 20.5],
];

const DIAMOND = [
  [12, 4.5],
  [14, 6.5],
  [12, 8.5],
  [10, 6.5],
];

const crcTable = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const typeBuf = Buffer.from(type, "ascii");
  const body = Buffer.concat([typeBuf, data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length, 0);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y += 1) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  return Buffer.concat([
    signature,
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function insidePolygon(x, y, polygon) {
  let inside = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i, i += 1) {
    const [xi, yi] = polygon[i];
    const [xj, yj] = polygon[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

const lerp = (a, b, t) => a + (b - a) * t;
const smooth = (edge0, edge1, x) => {
  const t = Math.min(Math.max((x - edge0) / (edge1 - edge0), 0), 1);
  return t * t * (3 - 2 * t);
};

function renderIcon(size) {
  const ss = 4; // supersampling factor for clean anti-aliasing
  const dim = size * ss;
  const buffer = Buffer.alloc(dim * dim * 4);

  const pad = dim * 0.17;
  const inner = dim - pad * 2;
  const scale = inner / 24;
  const originX = pad;
  const originY = pad;
  const radius = dim * 0.22;

  for (let y = 0; y < dim; y += 1) {
    for (let x = 0; x < dim; x += 1) {
      const idx = (y * dim + x) * 4;

      // Rounded-square alpha mask (macOS-style superellipse approximation)
      const cx = Math.min(Math.max(x, radius), dim - radius);
      const cy = Math.min(Math.max(y, radius), dim - radius);
      const dx = x - cx;
      const dy = y - cy;
      const dist = Math.sqrt(dx * dx + dy * dy);
      const mask = smooth(radius + 0.75, radius - 0.75, dist);

      if (mask <= 0) {
        buffer[idx + 3] = 0;
        continue;
      }

      // Vertical surface gradient
      const t = y / dim;
      const bg = [
        lerp(PALETTE.top[0], PALETTE.bottom[0], t),
        lerp(PALETTE.top[1], PALETTE.bottom[1], t),
        lerp(PALETTE.top[2], PALETTE.bottom[2], t),
      ];

      // Subtle cobalt atmosphere glow in the upper third
      const glowDist = Math.sqrt((x - dim * 0.5) ** 2 + (y - dim * 0.28) ** 2) / (dim * 0.55);
      const glow = Math.max(0, 1 - glowDist) ** 2 * 0.10;
      const color = [
        lerp(bg[0], PALETTE.accent[0], glow),
        lerp(bg[1], PALETTE.accent[1], glow),
        lerp(bg[2], PALETTE.accent[2], glow),
      ];

      // Emblem geometry in 24x24 design space
      const px = (x - originX) / scale;
      const py = (y - originY) / scale;

      let mark = 0;
      let accent = 0;
      if (insidePolygon(px, py, V_POLY)) mark = 1;
      if (insidePolygon(px, py, DIAMOND)) accent = 1;

      if (mark) {
        color[0] = lerp(color[0], PALETTE.mark[0], mark);
        color[1] = lerp(color[1], PALETTE.mark[1], mark);
        color[2] = lerp(color[2], PALETTE.mark[2], mark);
      }
      if (accent) {
        color[0] = lerp(color[0], PALETTE.accent[0], accent);
        color[1] = lerp(color[1], PALETTE.accent[1], accent);
        color[2] = lerp(color[2], PALETTE.accent[2], accent);
      }

      buffer[idx] = Math.round(color[0]);
      buffer[idx + 1] = Math.round(color[1]);
      buffer[idx + 2] = Math.round(color[2]);
      buffer[idx + 3] = Math.round(255 * mask);
    }
  }

  // Box-filter downsample to the requested size
  const out = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      for (let sy = 0; sy < ss; sy += 1) {
        for (let sx = 0; sx < ss; sx += 1) {
          const idx = ((y * ss + sy) * dim + (x * ss + sx)) * 4;
          r += buffer[idx];
          g += buffer[idx + 1];
          b += buffer[idx + 2];
          a += buffer[idx + 3];
        }
      }
      const n = ss * ss;
      const idx = (y * size + x) * 4;
      out[idx] = Math.round(r / n);
      out[idx + 1] = Math.round(g / n);
      out[idx + 2] = Math.round(b / n);
      out[idx + 3] = Math.round(a / n);
    }
  }
  return out;
}

function encodeIco(entries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(entries.length, 4);

  const dir = Buffer.alloc(16 * entries.length);
  let offset = header.length + dir.length;
  entries.forEach((entry, index) => {
    const base = index * 16;
    dir[base] = entry.size >= 256 ? 0 : entry.size;
    dir[base + 1] = entry.size >= 256 ? 0 : entry.size;
    dir[base + 2] = 0;
    dir[base + 3] = 0;
    dir.writeUInt16LE(1, base + 4);
    dir.writeUInt16LE(32, base + 6);
    dir.writeUInt32LE(entry.png.length, base + 8);
    dir.writeUInt32LE(offset, base + 12);
    offset += entry.png.length;
  });

  return Buffer.concat([header, dir, ...entries.map((entry) => entry.png)]);
}

const png = (size) => encodePng(size, size, renderIcon(size));

const files = [
  ["icon.png", png(512)],
  ["128x128@2x.png", png(256)],
  ["128x128.png", png(128)],
  ["32x32.png", png(32)],
  ["icon.ico", encodeIco([16, 24, 32, 48, 64, 128, 256].map((size) => ({ size, png: png(size) })))],
];

for (const [name, bytes] of files) {
  writeFileSync(join(iconDir, name), bytes);
  console.log(`icons: wrote ${name} (${bytes.length} bytes)`);
}
