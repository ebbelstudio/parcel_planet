// Contact sheet: every model rendered from the standard camera (35 degrees from above)
// next to its concept image. Small software rasteriser, no GPU or browser needed.
import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { RAW_DIR, SHEETS_DIR, loadModel } from './config.mjs';
import { bbox, collectTriangles, faceColor, io, sampleTexture } from './mesh.mjs';
import { Palette, hexToRgb } from './palette.mjs';
import { outputPath } from './process.mjs';

const TILE = 360;
const SS = 2; // supersampling

/** Renders a glb to a TILE x TILE png. yawDeg 0 looks at the front (+Z) face. */
export async function renderModel(path, view = {}) {
  const { tris, textures } = await collectTriangles(await io().read(path));
  return renderTris(tris, textures, view);
}

/** Several glbs placed at offsets [x,y,z] in one scene (used for the stacking test). */
export async function renderScene(items, view = {}) {
  const tris = [], textures = new Map();
  for (const { path, at } of items) {
    const r = await collectTriangles(await io().read(path));
    r.textures.forEach((v, k) => textures.set(k, v));
    for (const t of r.tris) tris.push({ ...t, p: t.p.map((p) => [p[0] + at[0], p[1] + at[1], p[2] + at[2]]) });
  }
  return renderTris(tris, textures, view);
}

async function renderTris(tris, textures, { yawDeg = 35, pitchDeg = 35, tint = null } = {}) {
  const palette = Palette.load();
  const bg = hexToRgb(palette.colors[palette.byId.get('light')].hex);
  const shadowCol = hexToRgb(palette.colors[palette.byId.get('shadow')].hex);
  const W = TILE * SS;
  const yaw = (yawDeg * Math.PI) / 180, pitch = (pitchDeg * Math.PI) / 180;
  // camera basis: looking from direction d towards the origin
  const d = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
  const right = [Math.cos(yaw), 0, -Math.sin(yaw)];
  const up = [d[1] * right[2] - d[2] * right[1], d[2] * right[0] - d[0] * right[2], d[0] * right[1] - d[1] * right[0]];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const proj = tris.map((t) => t.p.map((p) => [dot(p, right), dot(p, up), dot(p, d)]));
  const pb = bbox(proj.flat());
  const scale = (0.86 * W) / Math.max(pb.size[0], pb.size[1]);
  const ox = W / 2 - pb.center[0] * scale, oy = W / 2 + pb.center[1] * scale;

  const img = Buffer.alloc(W * W * 3);
  for (let i = 0; i < W * W; i++) img.set(bg, i * 3);
  const zbuf = new Float32Array(W * W).fill(-Infinity);
  const sun = [0.45, 0.8, 0.4].map((x) => x / Math.hypot(0.45, 0.8, 0.4));

  tris.forEach((t, ti) => {
    const s = proj[ti].map(([x, y, z]) => [ox + x * scale, oy - y * scale, z]);
    const [a, b, c] = t.p;
    const n = [
      (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
      (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
      (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
    ];
    const len = Math.hypot(...n) || 1;
    const light = 0.55 + 0.45 * Math.max(0, dot(n, sun) / len);
    // Textured faces are sampled per pixel (as the engine does); others use one colour.
    const tex = tint?.[t.material?.getName()] ? null : textures.get(t.material);
    const base = tint?.[t.material?.getName()] ?? faceColor(t, textures);
    const shade = (c) => c.map((v, k) => Math.round(shadowCol[k] + (v - shadowCol[k]) * light));
    // shade towards the warm shadow colour instead of black
    const col = base.map((v, k) => Math.round(shadowCol[k] + (v - shadowCol[k]) * light));
    const minX = Math.max(0, Math.floor(Math.min(s[0][0], s[1][0], s[2][0])));
    const maxX = Math.min(W - 1, Math.ceil(Math.max(s[0][0], s[1][0], s[2][0])));
    const minY = Math.max(0, Math.floor(Math.min(s[0][1], s[1][1], s[2][1])));
    const maxY = Math.min(W - 1, Math.ceil(Math.max(s[0][1], s[1][1], s[2][1])));
    const area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
    if (Math.abs(area) < 1e-9) return;
    for (let y = minY; y <= maxY; y++) {
      for (let x = minX; x <= maxX; x++) {
        const px = x + 0.5, py = y + 0.5;
        const w0 = ((s[1][0] - px) * (s[2][1] - py) - (s[2][0] - px) * (s[1][1] - py)) / area;
        const w1 = ((s[2][0] - px) * (s[0][1] - py) - (s[0][0] - px) * (s[2][1] - py)) / area;
        const w2 = 1 - w0 - w1;
        if (w0 < 0 || w1 < 0 || w2 < 0) continue;
        const z = w0 * s[0][2] + w1 * s[1][2] + w2 * s[2][2];
        const i = y * W + x;
        if (z <= zbuf[i]) continue;
        zbuf[i] = z;
        if (tex && t.uv) {
          const u = w0 * t.uv[0][0] + w1 * t.uv[1][0] + w2 * t.uv[2][0];
          const v = w0 * t.uv[0][1] + w1 * t.uv[1][1] + w2 * t.uv[2][1];
          img.set(shade(sampleTexture(tex, u, v)), i * 3);
        } else img.set(col, i * 3);
      }
    }
  });
  return sharp(img, { raw: { width: W, height: W, channels: 3 } }).resize(TILE, TILE).png().toBuffer();
}

const label = (text, width) =>
  Buffer.from(`<svg width="${width}" height="34" xmlns="http://www.w3.org/2000/svg"><text x="8" y="23" font-family="Helvetica, Arial" font-size="18" fill="#3B2F3A">${text}</text></svg>`);

/** One row per model: concept image, front-right view, back-left view. Two models per sheet row. */
export async function renderSheet(ids, out) {
  const palette = Palette.load();
  const bg = palette.colors[palette.byId.get('light')].hex;
  const cell = TILE * 4, rowH = TILE + 34;
  // Demo firm colours (sky blue / mustard) show which faces a parcel service would recolour.
  const demo = (id) => hexToRgb(palette.colors[palette.byId.get(id)].hex);
  const tint = { firm_primary: demo('sky_blue'), firm_secondary: demo('mustard') };
  const cols = 2;
  const rows = Math.ceil(ids.length / cols);
  const composites = [];
  for (const [i, id] of ids.entries()) {
    const model = loadModel(id);
    const left = (i % cols) * (cell + 24), top = Math.floor(i / cols) * rowH;
    const concept = ['concept_styled.png', 'concept.png'].map((f) => join(RAW_DIR, id, f)).find(existsSync);
    if (concept) composites.push({ input: await sharp(concept).resize(TILE, TILE, { fit: 'contain', background: bg }).flatten({ background: bg }).png().toBuffer(), left, top: top + 34 });
    const glb = outputPath(model);
    if (existsSync(glb)) {
      composites.push({ input: await renderModel(glb, { yawDeg: 35 }), left: left + TILE, top: top + 34 });
      composites.push({ input: await renderModel(glb, { yawDeg: 215 }), left: left + 2 * TILE, top: top + 34 });
      if (model.firm_colors) composites.push({ input: await renderModel(glb, { yawDeg: 35, tint }), left: left + 3 * TILE, top: top + 34 });
    }
    composites.push({ input: label(`${id}  (concept | front | back${model.firm_colors ? ' | firm colours demo' : ''})`, cell), left, top });
  }
  // Stacking test: all parcel tiers stacked on the 0.5 m grid (positions are pivots, bottom centre).
  const stackPlan = {
    prop_parcel_xl_a: [0, 0, 0],
    prop_parcel_m_a: [-0.25, 0.25, -0.5],
    prop_parcel_s_a: [0.25, 0.25, -0.625],
    prop_parcel_xs_a: [-0.375, 0.625, -0.625],
    prop_parcel_l_a: [0.25, 0.25, 0.5],
  };
  const stack = Object.entries(stackPlan)
    .map(([id, at]) => ({ path: outputPath(loadModel(id)), at }))
    .filter((s) => existsSync(s.path));
  let extraRows = 0;
  if (stack.length > 1) {
    const top = rows * rowH;
    composites.push({ input: label('stacking test: XL, L, M, S, XS on the 0.5 m grid', cell), left: 0, top });
    composites.push({ input: await renderScene(stack, { yawDeg: 35 }), left: 0, top: top + 34 });
    composites.push({ input: await renderScene(stack, { yawDeg: 215 }), left: TILE, top: top + 34 });
    extraRows = 1;
  }
  mkdirSync(SHEETS_DIR, { recursive: true });
  const file = out ?? join(SHEETS_DIR, `sheet_${new Date().toISOString().slice(0, 10)}.png`);
  await sharp({ create: { width: cols * cell + 24, height: (rows + extraRows) * rowH, channels: 3, background: bg } }).composite(composites).png().toFile(file);
  return file;
}
