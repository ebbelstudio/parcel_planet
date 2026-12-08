// Contact sheet: every model rendered from the standard camera (35 degrees from above)
// next to its concept image. Small software rasteriser, no GPU or browser needed.
import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { RAW_DIR, SHEETS_DIR, loadModel } from './config.mjs';
import { bbox, collectTriangles, faceColor, io, sampleAlpha, sampleTexture, trisPoints } from './mesh.mjs';
import { DECALS_DIR } from './decals.mjs';
import { Palette, hexToRgb } from './palette.mjs';
import { outputPath } from './process.mjs';

const TILE = 360;
const SS = 2; // supersampling

/** Renders a glb to a TILE x TILE png. yawDeg 0 looks at the front (+Z) face. */
export async function renderModel(path, view = {}) {
  const { tris, textures } = await collectTriangles(await io().read(path));
  return renderTris(tris, textures, view);
}

/**
 * Several glbs placed at offsets [x,y,z] in one scene (stacking test, service demo).
 * `decals` puts decal PNGs flat on the box faces, as the engine does at the socket_label_* nodes.
 */
export async function renderScene(items, view = {}) {
  const tris = [], textures = new Map();
  for (const { path, at, decals = [] } of items) {
    const r = await collectTriangles(await io().read(path));
    r.textures.forEach((v, k) => textures.set(k, v));
    const moved = r.tris.map((t) => ({ ...t, p: t.p.map((p) => [p[0] + at[0], p[1] + at[1], p[2] + at[2]]) }));
    tris.push(...moved);
    const box = bbox(trisPoints(moved));
    for (const d of decals) tris.push(...(await decalQuad(box, d, textures)));
  }
  return renderTris(tris, textures, view);
}

// Face frames: normal axis, outward sign, image-right axis and image-down axis (world unit vectors).
const FACES = {
  top: { n: [0, 1, 0], u: [1, 0, 0], v: [0, 0, 1] },
  front: { n: [0, 0, 1], u: [1, 0, 0], v: [0, -1, 0] },
  right: { n: [1, 0, 0], u: [0, 0, -1], v: [0, -1, 0] },
};

/** Two textured triangles for one decal, centred on a box face, `size` in metres. */
async function decalQuad(box, { face, name, size }, textures) {
  const f = FACES[face];
  const lift = 0.002; // 2 mm above the face so it wins the depth test
  const c = [0, 1, 2].map((k) => box.center[k] + f.n[k] * (box.size[k] / 2 + lift));
  const h = size / 2;
  const corner = (su, sv) => [0, 1, 2].map((k) => c[k] + f.u[k] * su * h + f.v[k] * sv * h);
  const key = { getName: () => `decal_${name}` };
  textures.set(key, await decalImage(name));
  const p = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)];
  const uv = [[0, 0], [1, 0], [1, 1], [0, 1]];
  return [[0, 1, 2], [0, 2, 3]].map((ix) => {
    const t = { p: ix.map((i) => p[i]), uv: ix.map((i) => uv[i]), material: key };
    // keep the winding outward so the face is lit like the box face below it
    const [a, b, cc] = t.p;
    const n = [0, 1, 2].map((k) => ((b[(k + 1) % 3] - a[(k + 1) % 3]) * (cc[(k + 2) % 3] - a[(k + 2) % 3]) - (b[(k + 2) % 3] - a[(k + 2) % 3]) * (cc[(k + 1) % 3] - a[(k + 1) % 3])));
    if (n[0] * f.n[0] + n[1] * f.n[1] + n[2] * f.n[2] < 0) [t.p[1], t.p[2], t.uv[1], t.uv[2]] = [t.p[2], t.p[1], t.uv[2], t.uv[1]];
    return t;
  });
}

const decalCache = new Map();
async function decalImage(name) {
  if (!decalCache.has(name)) {
    const { data, info } = await sharp(join(DECALS_DIR, `${name}.png`)).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
    decalCache.set(name, { data, width: info.width, height: info.height, channels: info.channels });
  }
  return decalCache.get(name);
}

export async function renderTris(tris, textures, { yawDeg = 35, pitchDeg = 35, tint = null } = {}) {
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
        if (tex && t.uv) {
          const u = w0 * t.uv[0][0] + w1 * t.uv[1][0] + w2 * t.uv[2][0];
          const v = w0 * t.uv[0][1] + w1 * t.uv[1][1] + w2 * t.uv[2][1];
          if (sampleAlpha(tex, u, v) < 128) continue; // cut-out decal edge
          zbuf[i] = z;
          img.set(shade(sampleTexture(tex, u, v)), i * 3);
        } else {
          zbuf[i] = z;
          img.set(col, i * 3);
        }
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
      // Procedural flowers have no concept: show the petal tinted with two more of its colours.
      const petals = model.procedural?.petal_colors ?? [];
      for (const [k, slot] of [[1, 0], [2, 3]]) {
        if (petals[k]) composites.push({ input: await renderModel(glb, { yawDeg: 35, tint: { petal: demo(petals[k]) } }), left: left + slot * TILE, top: top + 34 });
      }
    }
    const views = model.procedural ? 'petal tint | front | back | petal tint' : `concept | front | back${model.firm_colors ? ' | firm colours demo' : ''}`;
    composites.push({ input: label(`${id}  (${views})`, cell), left, top });
  }
  // Stacking test like DIN A sheets: one parcel next to two of the tier below, which fill
  // exactly the same box (positions are pivots, bottom centre).
  const stackPlan = [
    ['prop_parcel_xl_a', [0, 0, 0]],
    ['prop_parcel_l_a', [0.625, 0, 0]],
    ['prop_parcel_l_a', [0.625, 0.25, 0]],
    ['prop_parcel_m_a', [1.25, 0, -0.125]],
    ['prop_parcel_m_a', [1.25, 0, 0.125]],
    ['prop_parcel_s_a', [1.75, 0, 0]],
    ['prop_parcel_s_a', [2.0, 0, 0]],
    ['prop_parcel_xs_a', [2.5, 0, 0]],
    ['prop_parcel_xs_a', [2.5, 0.125, 0]],
  ];
  const stack = stackPlan
    .map(([id, at]) => ({ path: outputPath(loadModel(id)), at }))
    .filter((s) => existsSync(s.path));
  let extraRows = 0;
  if (stack.length > 1) {
    const top = rows * rowH;
    composites.push({ input: label('stacking test: XL = 2 L, L = 2 M, M = 2 S, S = 2 XS', cell), left: 0, top });
    composites.push({ input: await renderScene(stack, { yawDeg: 35 }), left: 0, top: top + 34 });
    composites.push({ input: await renderScene(stack, { yawDeg: 215 }), left: TILE, top: top + 34 });
    extraRows = 1;
  }
  // Service demo: the M parcel with the shipping label on top and the service symbol on the
  // sides. Which symbol belongs to which service is game data; this only shows the look.
  const mPath = outputPath(loadModel('prop_parcel_m_a'));
  if (existsSync(mPath) && existsSync(join(DECALS_DIR, 'shipping_label.png'))) {
    const services = [[], ['fragile', 'this_side_up'], ['cooled', 'cooled'], ['express', 'express'], ['value', 'value']];
    const items = services.map(([front, right], i) => ({
      path: mPath,
      at: [i * 0.8, 0, 0],
      decals: [
        { face: 'top', name: 'shipping_label', size: 0.18 },
        ...(front ? [{ face: 'front', name: front, size: 0.17 }, { face: 'right', name: right, size: 0.17 }] : []),
      ],
    }));
    const top = (rows + extraRows) * rowH;
    composites.push({ input: label('services: standard, fragile, cooled, express, value (decals on socket_label_*)', cell), left: 0, top });
    const groups = [items.slice(0, 2), items.slice(2, 4), items.slice(4)];
    for (const [g, group] of groups.entries()) {
      const placed = group.map((it, k) => ({ ...it, at: [k * 0.8, 0, 0] }));
      composites.push({ input: await renderScene(placed, { yawDeg: 35 }), left: g * TILE, top: top + 34 });
    }
    extraRows++;
  }
  mkdirSync(SHEETS_DIR, { recursive: true });
  const file = out ?? join(SHEETS_DIR, `sheet_${new Date().toISOString().slice(0, 10)}.png`);
  await sharp({ create: { width: cols * cell + 24, height: (rows + extraRows) * rowH, channels: 3, background: bg } }).composite(composites).png().toFile(file);
  return file;
}
