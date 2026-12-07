// Decals (shipping label, service symbols): SVG sources in assets/decals/src are rendered to
// small PNGs with palette colours only. They go onto socket_label_* nodes at run time, so
// models never carry text or symbols themselves.
import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { REPO } from './config.mjs';
import { Palette } from './palette.mjs';

export const DECALS_DIR = join(REPO, 'assets/decals');
export const DECAL_SIZE = 128;

export const listDecals = () =>
  readdirSync(join(DECALS_DIR, 'src')).filter((f) => f.endsWith('.svg')).map((f) => f.slice(0, -4)).sort();

/** Hex colours used in an SVG source; all of them must be palette colours. */
export function svgColors(svg) {
  return [...new Set([...svg.matchAll(/#[0-9A-Fa-f]{6}\b/g)].map((m) => m[0].toUpperCase()))];
}

/** Renders one decal; alpha becomes 0 or 255 and every visible pixel a palette colour. */
export async function renderDecal(name) {
  const palette = new Palette(Palette.load().colors); // no chroma boost: sources are already palette colours
  const svg = readFileSync(join(DECALS_DIR, 'src', `${name}.svg`));
  const { data, info } = await sharp(svg, { density: 300 })
    .resize(DECAL_SIZE, DECAL_SIZE)
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  for (let p = 0; p < data.length; p += 4) {
    if (data[p + 3] < 128) {
      data[p] = data[p + 1] = data[p + 2] = data[p + 3] = 0;
      continue;
    }
    const [r, g, b] = palette.colors[palette.nearest(data[p], data[p + 1], data[p + 2])].rgb;
    data[p] = r, data[p + 1] = g, data[p + 2] = b, data[p + 3] = 255;
  }
  mkdirSync(DECALS_DIR, { recursive: true });
  const out = join(DECALS_DIR, `${name}.png`);
  await sharp(data, { raw: { width: info.width, height: info.height, channels: 4 } }).png().toFile(out);
  return out;
}
