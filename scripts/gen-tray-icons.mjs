// Draws the tray icons (src-tauri/icons/tray/*.ico): the brand gauge in one ink, for dark and
// light taskbars, in three states told apart by shape as well as color.
// Usage: node scripts/gen-tray-icons.mjs
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const OUT = join(dirname(fileURLToPath(import.meta.url)), "..", "src-tauri", "icons", "tray");
const SIZES = [16, 20, 24, 28, 32, 40, 48, 64];
const SAMPLES = 8;
/** `oscuro` is for a dark taskbar, `claro` for a light one. */
const INKS = { oscuro: [255, 255, 255], claro: [28, 30, 44] };
const BADGES = {
  normal: null,
  trabajando: { oscuro: [92, 174, 255], claro: [37, 99, 235] },
  alerta: { oscuro: [255, 190, 84], claro: [194, 84, 10] },
};

// Geometry on a 32-unit canvas.
const C = 15;
const R = 11.5;
const BADGE = { x: 24, y: 24, r: 7.5 };
const len = Math.hypot;

function segment(x, y, ax, ay, bx, by) {
  const t = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2);
  const k = Math.max(0, Math.min(1, t));
  return len(x - ax - k * (bx - ax), y - ay - k * (by - ay));
}

/** Opacity of the gauge at a point. */
function gauge(x, y) {
  const d = len(x - C, y - C);
  const onRing = Math.abs(d - R);
  const needle = segment(x, y, C, C, C + 6.4, C - 6.4);
  if (d < 3.4 || needle < 1.6) return 1;
  if (x >= C && y <= C && onRing < 2.1) return 1;
  return onRing < 1.7 ? 0.62 : 0;
}

/** Down-pointing distance to the alert triangle (negative inside). */
function triangle(x, y) {
  const { x: bx, y: by } = BADGE;
  const slope = 0.577;
  const side = Math.abs(x - bx) - (y - (by - 8)) * slope;
  return Math.max(side * 0.866, y - (by + 6.6));
}

function pixel(x, y, theme, state) {
  const badge = BADGES[state];
  if (badge) {
    const shape = state === "alerta" ? triangle(x, y) : len(x - BADGE.x, y - BADGE.y) - BADGE.r;
    if (shape < 0) {
      const bx = x - BADGE.x;
      const by = y - BADGE.y;
      const mark =
        state === "alerta"
          ? Math.abs(bx) < 1 && by > -3.6 && by < 2.2
            ? true
            : len(bx, by - 4.4) < 1.15
          : Math.abs(by) < 1.5 && Math.min(Math.abs(bx), Math.abs(Math.abs(bx) - 4.2)) < 1.5;
      const ink = theme === "oscuro" ? [18, 22, 34] : [255, 255, 255];
      return [...(mark ? ink : badge[theme]), 1];
    }
    // Gap that separates the badge from the gauge.
    if (shape < 1.8) return [0, 0, 0, 0];
  }
  return [...INKS[theme], gauge(x, y)];
}

function render(size, theme, state) {
  const rgba = new Uint8Array(size * size * 4);
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      const sum = [0, 0, 0, 0];
      for (let s = 0; s < SAMPLES * SAMPLES; s++) {
        const x = ((px + ((s % SAMPLES) + 0.5) / SAMPLES) * 32) / size;
        const y = ((py + (Math.floor(s / SAMPLES) + 0.5) / SAMPLES) * 32) / size;
        const [r, g, b, a] = pixel(x, y, theme, state);
        sum[0] += r * a;
        sum[1] += g * a;
        sum[2] += b * a;
        sum[3] += a;
      }
      const o = (py * size + px) * 4;
      if (sum[3] > 0) for (let c = 0; c < 3; c++) rgba[o + c] = Math.round(sum[c] / sum[3]);
      rgba[o + 3] = Math.round((sum[3] / SAMPLES ** 2) * 255);
    }
  }
  return rgba;
}

/** Uncompressed 32-bit frame: bottom-up BGRA followed by an empty mask. */
function frame(size, rgba) {
  const maskRow = Math.ceil(size / 32) * 4;
  const buf = Buffer.alloc(40 + size * size * 4 + maskRow * size);
  buf.writeUInt32LE(40, 0);
  buf.writeInt32LE(size, 4);
  buf.writeInt32LE(size * 2, 8);
  buf.writeUInt16LE(1, 12);
  buf.writeUInt16LE(32, 14);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const from = ((size - 1 - y) * size + x) * 4;
      const to = 40 + (y * size + x) * 4;
      buf[to] = rgba[from + 2];
      buf[to + 1] = rgba[from + 1];
      buf[to + 2] = rgba[from];
      buf[to + 3] = rgba[from + 3];
    }
  }
  return buf;
}

mkdirSync(OUT, { recursive: true });
for (const theme of Object.keys(INKS)) {
  for (const state of Object.keys(BADGES)) {
    const frames = SIZES.map((s) => frame(s, render(s, theme, state)));
    const head = Buffer.alloc(6 + 16 * SIZES.length);
    head.writeUInt16LE(1, 2);
    head.writeUInt16LE(SIZES.length, 4);
    let offset = head.length;
    SIZES.forEach((size, i) => {
      const e = 6 + 16 * i;
      head[e] = size;
      head[e + 1] = size;
      head.writeUInt16LE(1, e + 4);
      head.writeUInt16LE(32, e + 6);
      head.writeUInt32LE(frames[i].length, e + 8);
      head.writeUInt32LE(offset, e + 12);
      offset += frames[i].length;
    });
    writeFileSync(join(OUT, `${state}-${theme}.ico`), Buffer.concat([head, ...frames]));
  }
}
