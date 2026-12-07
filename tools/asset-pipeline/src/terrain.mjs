// Tileable ground textures (grass, soil, sand, rock, water) from periodic value noise.
// Every pixel is a palette colour; settings live in assets/pipeline/terrain.json.
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { PIPELINE_DIR, REPO } from './config.mjs';
import { Palette } from './palette.mjs';

export const TERRAIN_DIR = join(REPO, 'assets/terrain');
export const loadTerrain = () => JSON.parse(readFileSync(join(PIPELINE_DIR, 'terrain.json'), 'utf8'));

/** Deterministic PRNG (mulberry32). */
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Value noise on a grid that wraps around, so the tile repeats without seams. */
export function periodicNoise(size, cells, rand) {
  const grid = Array.from({ length: cells * cells }, rand);
  const at = (x, y) => grid[((y + cells) % cells) * cells + ((x + cells) % cells)];
  const smooth = (t) => t * t * (3 - 2 * t);
  const out = new Float32Array(size * size);
  const step = size / cells;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const gx = x / step, gy = y / step;
      const x0 = Math.floor(gx), y0 = Math.floor(gy);
      const tx = smooth(gx - x0), ty = smooth(gy - y0);
      const a = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * tx;
      const b = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * tx;
      out[y * size + x] = a + (b - a) * ty;
    }
  }
  return out;
}

/** RGB buffer of one ground type. */
export function terrainPixels(type, cfg = loadTerrain(), palette = Palette.load()) {
  const t = cfg.types[type];
  if (!t) throw new Error(`unknown terrain type '${type}'`);
  const { size } = cfg;
  for (const c of t.cells) if (size % c) throw new Error(`${type}: cells ${c} must divide size ${size}`);
  const rand = rng(cfg.seed + [...type].reduce((s, ch) => s * 31 + ch.charCodeAt(0), 0));
  const octaves = t.cells.map((c) => periodicNoise(size, c, rand));
  const colors = t.layers.map((l) => {
    const i = palette.byId.get(l.color);
    if (i === undefined) throw new Error(`${type}: unknown colour '${l.color}'`);
    return { from: l.from, rgb: palette.colors[i].rgb };
  });
  const data = Buffer.alloc(size * size * 3);
  for (let p = 0; p < size * size; p++) {
    const v = octaves.reduce((s, o, k) => s + o[p] * t.weights[k], 0);
    let rgb = colors[0].rgb;
    for (const c of colors) if (v >= c.from) rgb = c.rgb;
    data.set(rgb, p * 3);
  }
  return { data, size };
}

export async function renderTerrain(type) {
  const { data, size } = terrainPixels(type);
  mkdirSync(TERRAIN_DIR, { recursive: true });
  const out = join(TERRAIN_DIR, `${type}.png`);
  await sharp(data, { raw: { width: size, height: size, channels: 3 } }).png().toFile(out);
  return out;
}
