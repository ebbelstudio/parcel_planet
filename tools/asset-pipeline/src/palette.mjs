// Fixed 24-colour palette: nearest-colour lookup in OKLab and pixel snapping.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { PIPELINE_DIR, loadStyle } from './config.mjs';

export function hexToRgb(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

const toLinear = (c) => {
  c /= 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};

export function rgbToOklab([r, g, b]) {
  const lr = toLinear(r), lg = toLinear(g), lb = toLinear(b);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

export class Palette {
  constructor(colors, { chromaBoost = 1 } = {}) {
    this.chromaBoost = chromaBoost;
    this.colors = colors.map((c) => ({ ...c, rgb: hexToRgb(c.hex), lab: rgbToOklab(hexToRgb(c.hex)) }));
    this.byId = new Map(this.colors.map((c, i) => [c.id, i]));
    this.exact = new Set(this.colors.map((c) => (c.rgb[0] << 16) | (c.rgb[1] << 8) | c.rgb[2]));
    // a palette colour is always itself, whatever the chroma boost does
    // to its neighbours (terracotta_light would fall onto coral)
    this.cache = new Map(this.colors.map((c, i) => [(c.rgb[0] << 16) | (c.rgb[1] << 8) | c.rgb[2], i]));
  }

  static load() {
    return new Palette(JSON.parse(readFileSync(join(PIPELINE_DIR, 'palette.json'), 'utf8')).colors, {
      chromaBoost: loadStyle().post.chroma_boost ?? 1,
    });
  }

  /** Index of the nearest palette colour (OKLab distance, input chroma raised by chromaBoost). */
  nearest(r, g, b) {
    const key = (r << 16) | (g << 8) | b;
    let idx = this.cache.get(key);
    if (idx !== undefined) return idx;
    const [L, a0, b0] = rgbToOklab([r, g, b]);
    const A = a0 * this.chromaBoost, B = b0 * this.chromaBoost;
    let best = Infinity;
    for (let i = 0; i < this.colors.length; i++) {
      const [l2, a2, b2] = this.colors[i].lab;
      const d = (L - l2) ** 2 + (A - a2) ** 2 + (B - b2) ** 2;
      if (d < best) (best = d), (idx = i);
    }
    this.cache.set(key, idx);
    return idx;
  }

  isExact(r, g, b) {
    return this.exact.has((r << 16) | (g << 8) | b);
  }

  /** Snaps RGBA pixels in place to the palette. Alpha becomes opaque. Returns per-colour pixel counts. */
  snapPixels(data, channels) {
    const counts = new Array(this.colors.length).fill(0);
    for (let p = 0; p < data.length; p += channels) {
      const i = this.nearest(data[p], data[p + 1], data[p + 2]);
      const [r, g, b] = this.colors[i].rgb;
      data[p] = r, data[p + 1] = g, data[p + 2] = b;
      if (channels === 4) data[p + 3] = 255;
      counts[i]++;
    }
    return counts;
  }

  /** Share of pixels that are exactly a palette colour. */
  exactShare(data, channels) {
    let hit = 0, total = 0;
    for (let p = 0; p < data.length; p += channels, total++) if (this.isExact(data[p], data[p + 1], data[p + 2])) hit++;
    return total ? hit / total : 0;
  }
}
