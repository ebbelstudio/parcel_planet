// Procedural models built in code instead of Meshy (flowers, Keith 07.12.2026).
// A flower clump has three materials: base (stems and leaves), petal and center. The game
// tints "petal" per instance with one of the palette colours listed in the template
// (petal_colors), so one model gives many flower colours.
import { Document } from '@gltf-transform/core';
import { mkdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { loadStyle } from './config.mjs';
import { io } from './mesh.mjs';
import { Palette, hexToRgb } from './palette.mjs';

/** Deterministic PRNG (mulberry32), same as terrain. */
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const ring = (n, r, y, phase = 0) =>
  Array.from({ length: n }, (_, i) => {
    const a = phase + (i / n) * Math.PI * 2;
    return [Math.cos(a) * r, y, Math.sin(a) * r];
  });

/** Triangle soup per material: { base: [[p,p,p],...], petal: [...], center: [...] }. */
class Soup {
  constructor() { this.parts = { container: [], soil: [], base: [], petal: [], center: [] }; }
  tri(mat, a, b, c) { this.parts[mat].push([a, b, c]); }
  // callers list corners so the face looks the other way; flipping here keeps normals outward
  quad(mat, a, b, c, d) { this.tri(mat, a, c, b); this.tri(mat, a, d, c); }
  /** Closed prism between two rings (stem, spike). */
  prism(mat, n, r0, y0, r1, y1, at) {
    const lo = ring(n, r0, y0).map((p) => add(p, at)), hi = ring(n, r1, y1).map((p) => add(p, at));
    for (let i = 0; i < n; i++) this.quad(mat, lo[i], lo[(i + 1) % n], hi[(i + 1) % n], hi[i]);
    const top = add([0, y1, 0], at);
    for (let i = 0; i < n; i++) this.tri(mat, hi[(i + 1) % n], hi[i], top);
  }
  /** Flat disc (center of daisy, sunflower). */
  disc(mat, n, r, y, at) {
    const c = add([0, y, 0], at), rim = ring(n, r, y).map((p) => add(p, at));
    for (let i = 0; i < n; i++) this.tri(mat, c, rim[(i + 1) % n], rim[i]);
  }
}
const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];

// Every shape gets (soup, foot point, stem height, rand) and adds one flower.
const SHAPES = {
  // cup of five upright petals
  tulip(s, at, h, rand) {
    s.prism('base', 4, 0.012, 0, 0.01, h, at);
    const lo = ring(5, 0.025, h, 0).map((p) => add(p, at)), hi = ring(5, 0.05, h + 0.07, 0.3).map((p) => add(p, at));
    for (let i = 0; i < 5; i++) s.quad('petal', lo[i], lo[(i + 1) % 5], hi[(i + 1) % 5], hi[i]);
    s.disc('petal', 5, 0.025, h, at);
    leaf(s, at, h * 0.45, 0.09, rand() * Math.PI * 2);
  },
  // flat ring of eight petals around a disc
  daisy(s, at, h, rand) {
    s.prism('base', 4, 0.01, 0, 0.008, h, at);
    s.disc('center', 6, 0.025, h + 0.004, at);
    const inner = ring(8, 0.02, h, 0).map((p) => add(p, at)), outer = ring(8, 0.09, h - 0.01, Math.PI / 8).map((p) => add(p, at));
    for (let i = 0; i < 8; i++) s.tri('petal', inner[i], inner[(i + 1) % 8], outer[i]);
    leaf(s, at, h * 0.3, 0.07, rand() * Math.PI * 2);
  },
  // tapered spike of blossoms (lupine-like)
  spike(s, at, h, rand) {
    s.prism('base', 4, 0.01, 0, 0.008, h * 0.55, at);
    s.prism('petal', 5, 0.035, h * 0.55, 0.006, h, at);
    leaf(s, at, h * 0.25, 0.1, rand() * Math.PI * 2);
  },
  // tall stem, big flat head with a dark center
  sun(s, at, h, rand) {
    const turn = rand() * Math.PI * 2;
    s.prism('base', 5, 0.02, 0, 0.016, h, at);
    const head = add(at, [Math.cos(turn) * 0.04, 0, Math.sin(turn) * 0.04]);
    s.disc('center', 8, 0.07, h + 0.01, head);
    const inner = ring(12, 0.07, h, 0).map((p) => add(p, head)), outer = ring(12, 0.15, h - 0.02, Math.PI / 12).map((p) => add(p, head));
    for (let i = 0; i < 12; i++) s.tri('petal', inner[i], inner[(i + 1) % 12], outer[i]);
    leaf(s, at, h * 0.4, 0.16, turn);
    leaf(s, at, h * 0.65, 0.13, turn + Math.PI);
  },
};

// Containers: the flowers stand on the soil surface at height `top` and stay inside `inner`
// (half extents x and z). Materials "container" and "soil".
const CONTAINERS = {
  // raised wooden bed: outer box, rim, inner walls down to the soil
  bed(s, size, c) {
    const [w, , d] = size, h = c.height, t = c.wall ?? 0.08, soil = h - (c.soil_drop ?? 0.06);
    const [X, Z, x, z] = [w / 2, d / 2, w / 2 - t, d / 2 - t];
    const rect = (hx, hz, y) => [[-hx, y, -hz], [hx, y, -hz], [hx, y, hz], [-hx, y, hz]];
    const ob = rect(X, Z, 0), ot = rect(X, Z, h), it = rect(x, z, h), is = rect(x, z, soil);
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4;
      s.quad('container', ob[i], ob[j], ot[j], ot[i]); // outside
      s.quad('container', ot[i], ot[j], it[j], it[i]); // rim
      s.quad('container', it[i], it[j], is[j], is[i]); // inside
    }
    s.quad('soil', is[0], is[1], is[2], is[3]);
    return { top: soil, inner: [x - 0.04, z - 0.04] };
  },
  // octagonal pot, wider at the top, with a soil disc below the rim
  pot(s, size, c) {
    const h = c.height, r = size[0] / 2, rb = r * (c.foot ?? 0.7), n = 8;
    const soil = h - (c.soil_drop ?? 0.04), ri = r - (c.wall ?? 0.04);
    const bot = ring(n, rb, 0), top = ring(n, r, h), inTop = ring(n, ri, h), inSoil = ring(n, ri - 0.01, soil);
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      s.quad('container', bot[i], bot[j], top[j], top[i]);
      s.quad('container', top[i], top[j], inTop[j], inTop[i]);
      s.quad('container', inTop[i], inTop[j], inSoil[j], inSoil[i]);
    }
    s.disc('soil', n, ri - 0.01, soil, [0, 0, 0]);
    return { top: soil, inner: [(ri - 0.05) * 0.75, (ri - 0.05) * 0.75] };
  },
};

function leaf(s, at, y, len, turn = 0) {
  const d = [Math.cos(turn), 0, Math.sin(turn)];
  const a = add(at, [0, y, 0]);
  const tip = add(at, [d[0] * len, y + len * 0.5, d[2] * len]);
  const side = [-d[2] * len * 0.25, 0, d[0] * len * 0.25];
  const mid = add(at, [d[0] * len * 0.5, y + len * 0.15, d[2] * len * 0.5]);
  s.tri('base', a, add(mid, side), tip);
  s.tri('base', a, tip, add(mid, side.map((v) => -v)));
}

/** Linear base colour factor from a palette id. */
function factor(palette, id) {
  const i = palette.byId.get(id);
  if (i === undefined) throw new Error(`unknown palette colour '${id}'`);
  const srgb = hexToRgb(palette.colors[i].hex).map((v) => v / 255);
  return [...srgb.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)), 1];
}

/** Builds a flower clump glb for a template with source "procedural". */
export async function buildProcedural(model, outPath) {
  const g = model.procedural;
  const shape = SHAPES[g.shape];
  if (!shape) throw new Error(`${model.id}: unknown procedural shape '${g.shape}'`);
  const style = loadStyle();
  const palette = Palette.load();
  const rand = rng(g.seed ?? 1);
  const s = new Soup();
  // free clumps scatter over a square of half size `spread` (metres)
  let ground = { top: 0, inner: [g.spread ?? 0.3, g.spread ?? 0.3] };
  if (g.container) {
    const build = CONTAINERS[g.container.kind];
    if (!build) throw new Error(`${model.id}: unknown container '${g.container.kind}'`);
    ground = build(s, model.size_m, g.container);
  }
  for (let i = 0; i < g.count; i++) {
    const at = [(rand() * 2 - 1) * ground.inner[0], ground.top, (rand() * 2 - 1) * ground.inner[1]];
    // build at the origin, then scale and move, so containers can use bigger flowers
    const one = new Soup();
    shape(one, [0, 0, 0], g.height[0] + rand() * (g.height[1] - g.height[0]), rand);
    const k = g.flower_scale ?? 1;
    for (const p of new Set(Object.values(one.parts).flat(2))) [p[0], p[1], p[2]] = [p[0] * k + at[0], p[1] * k + at[1], p[2] * k + at[2]];
    for (const [mat, tris] of Object.entries(one.parts)) s.parts[mat].push(...tris);
  }

  // A free clump is centred on its footprint so the pivot sits at the bottom centre.
  if (!g.container) {
    const pts = [...new Set(Object.values(s.parts).flat(2))]; // points are shared between triangles
    const mid = [0, 2].map((k) => (Math.min(...pts.map((p) => p[k])) + Math.max(...pts.map((p) => p[k]))) / 2);
    for (const p of pts) { p[0] -= mid[0]; p[2] -= mid[1]; }
  }

  const doc = new Document();
  doc.createBuffer();
  doc.getRoot().getAsset().generator = 'parcel-planet asset-pipeline (procedural)';
  doc.getRoot().setExtras({ pp_asset_id: model.id, procedural: g.shape, petal_colors: g.petal_colors });
  const root = doc.createNode(model.id);
  doc.createScene(model.id).addChild(root);
  const colours = { container: g.container?.color, soil: g.container?.soil ?? 'soil', base: g.stem_color, petal: g.petal_colors[0], center: g.center_color };
  const mesh = doc.createMesh(model.id);
  for (const [mat, tris] of Object.entries(s.parts)) {
    if (!tris.length) continue;
    const pos = new Float32Array(tris.flat(2));
    const nrm = new Float32Array(pos.length);
    tris.forEach(([a, b, c], t) => {
      const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
      let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
      const l = Math.hypot(...n) || 1;
      n = n.map((x) => x / l);
      for (let k = 0; k < 3; k++) nrm.set(n, (t * 3 + k) * 3);
    });
    const material = doc.createMaterial(mat)
      .setBaseColorFactor(factor(palette, colours[mat]))
      .setRoughnessFactor(style.post.roughness)
      .setMetallicFactor(style.post.metallic)
      .setDoubleSided(true);
    mesh.addPrimitive(doc.createPrimitive()
      .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(pos))
      .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(nrm))
      .setMaterial(material));
  }
  root.addChild(doc.createNode('body').setMesh(mesh));
  mkdirSync(dirname(outPath), { recursive: true });
  await io().write(outPath, doc);
  return { triangles: Object.values(s.parts).reduce((n, t) => n + t.length, 0) };
}
