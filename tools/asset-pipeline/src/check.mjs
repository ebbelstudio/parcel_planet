// Stage 5: acceptance checks from docs/specs/art-style-und-modell-pipeline.md ("Prüfung und Freigabe").
// Reads the written glb from disk; never trusts what the processing step believes it did.
import { existsSync, readFileSync } from 'node:fs';
import { basename, dirname } from 'node:path';
import { loadModel, loadStyle } from './config.mjs';
import { bbox, collectTriangles, decodeTexture, io, trisPoints } from './mesh.mjs';
import { metaPath, updateMetaCheck } from './meta.mjs';
import { Palette } from './palette.mjs';
import { outputPath } from './process.mjs';

export const NAME_RE = /^(chr|veh|bld|conv|int|prop|nat)_[a-z0-9]+(_[a-z0-9]+)*_v\d{2}\.glb$/;

export async function checkModel(id, { writeMeta = true } = {}) {
  const style = loadStyle();
  const model = loadModel(id);
  const palette = Palette.load();
  const path = outputPath(model);
  const failures = [];
  const fail = (msg) => failures.push(msg);
  if (!existsSync(path)) return { id, ok: false, failures: [`missing ${path}`], triangles: 0, size: [0, 0, 0], paletteShare: 0 };

  // naming and location
  if (!NAME_RE.test(basename(path))) fail(`file name ${basename(path)} breaks the naming rule`);
  if (basename(dirname(path)) !== id.split('_')[0]) fail('file is not in assets/models/<prefix>/');
  if (!existsSync(metaPath(model))) fail('meta.ron missing');

  const doc = await io().read(path);
  const { tris } = await collectTriangles(doc);

  // triangle budget
  const [lo, hi] = model.category.triangles;
  if (tris.length < lo || tris.length > hi) fail(`triangles ${tris.length} outside budget ${lo}..${hi}`);

  // size within tolerance of target on every given axis
  const b = bbox(trisPoints(tris));
  const tol = model.stackable ? style.post.stack_size_tolerance : style.post.size_tolerance;
  if (model.fit_axis === 'within') {
    const given = [0, 1, 2].filter((k) => model.size_m[k]);
    for (const k of given) if (b.size[k] > model.size_m[k] * (1 + tol)) fail(`size ${'xyz'[k]} ${b.size[k].toFixed(2)} m larger than its footprint ${model.size_m[k]} m`);
    if (!given.some((k) => Math.abs(b.size[k] - model.size_m[k]) / model.size_m[k] <= tol)) fail('model fills its footprint on no axis');
  } else {
    model.size_m.forEach((t, k) => {
      if (t && Math.abs(b.size[k] - t) / t > tol) fail(`size ${'xyz'[k]} ${b.size[k].toFixed(2)} m not within ${tol * 100}% of ${t} m`);
    });
  }

  // stackable: top and bottom must be nearly flat over most of the footprint, so items
  // stack on their declared box size without visible gaps (no vertices are moved for this)
  if (model.stackable) {
    const footprint = b.size[0] * b.size[2];
    const band = (model.stack_cap_band ?? style.post.stack_cap_band) * b.size[1];
    const capArea = (y) => tris.reduce((a, t) => {
      if (!t.p.every((p) => Math.abs(p[1] - y) <= band)) return a;
      const [p0, p1, p2] = t.p;
      return a + Math.abs((p1[0] - p0[0]) * (p2[2] - p0[2]) - (p2[0] - p0[0]) * (p1[2] - p0[2])) / 2;
    }, 0);
    for (const [name, y] of [['top', b.max[1]], ['bottom', b.min[1]]]) {
      const share = capArea(y) / footprint;
      if (share < style.post.stack_min_cap_share) fail(`flat ${name} covers only ${(share * 100).toFixed(0)}% of the footprint`);
    }
  }

  // terraced houses stand wall to wall: both side walls must be flat over most of their
  // area, with nothing (roof overhang, balconies) sticking out sideways (Keith 07.12.2026)
  if (model.terraced) {
    const band = 0.02 * b.size[0];
    const sideArea = (x) => tris.reduce((a, t) => {
      if (!t.p.every((p) => Math.abs(p[0] - x) <= band)) return a;
      const [p0, p1, p2] = t.p;
      return a + Math.abs((p1[1] - p0[1]) * (p2[2] - p0[2]) - (p2[1] - p0[1]) * (p1[2] - p0[2])) / 2;
    }, 0);
    for (const [name, x] of [['left', b.max[0]], ['right', b.min[0]]]) {
      const share = sideArea(x) / (b.size[1] * b.size[2]);
      if (share < style.post.terraced_min_side_share) fail(`flat ${name} side wall covers only ${(share * 100).toFixed(0)}% of the side`);
    }
  }

  // non-uniform squeeze stays moderate, otherwise the model loses its shape
  const scaleMatch = existsSync(metaPath(model)) && readFileSync(metaPath(model), 'utf8').match(/scale: \(([^)]*)\)/);
  if (scaleMatch) {
    const sc = scaleMatch[1].split(',').map(Number);
    const stretch = Math.max(...sc) / Math.min(...sc);
    const limit = model.max_axis_stretch ?? (model.stackable ? style.post.stack_max_axis_stretch : style.post.max_axis_stretch);
    if (stretch > limit) fail(`axis stretch ${stretch.toFixed(2)} above ${limit}`);
  }

  // pivot bottom centre (vehicles: between the axles, so only x and y are strict)
  const eps = 0.02 * Math.max(...b.size);
  if (Math.abs(b.min[1]) > 1e-3) fail(`model does not stand on y=0 (min y ${b.min[1].toFixed(3)})`);
  if (Math.abs(b.center[0]) > eps) fail(`pivot not centred in x (${b.center[0].toFixed(3)})`);
  if (!id.startsWith('veh_') && Math.abs(b.center[2]) > eps) fail(`pivot not centred in z (${b.center[2].toFixed(3)})`);

  // front +Z: long horizontal axis along Z where the target says so
  const [tx, , tz] = model.size_m;
  if (tx && tz && tz > tx * 1.2 && b.size[2] < b.size[0]) fail('long axis is not Z (front must face +Z)');

  // materials: palette share, roughness, metal, texture size
  let hit = 0, total = 0;
  for (const mat of doc.getRoot().listMaterials()) {
    if (Math.abs(mat.getRoughnessFactor() - style.post.roughness) > 1e-6 && !/glass|metal/.test(mat.getName())) fail(`material ${mat.getName()} roughness ${mat.getRoughnessFactor()}`);
    if (mat.getMetallicFactor() !== style.post.metallic && !/metal/.test(mat.getName())) fail(`material ${mat.getName()} metallic ${mat.getMetallicFactor()}`);
    const img = await decodeTexture(mat.getBaseColorTexture());
    if (!img) continue;
    const limit = model.texture_size ?? style.post.texture_size;
    if (img.width > limit || img.height > limit) fail(`texture ${img.width}x${img.height} larger than ${limit}`);
    const n = img.width * img.height;
    hit += palette.exactShare(img.data, img.channels) * n;
    total += n;
  }
  const paletteShare = total ? hit / total : 1;
  if (paletteShare < style.post.palette_min_share) fail(`only ${(paletteShare * 100).toFixed(1)}% of texture pixels on palette`);

  // required nodes and materials
  const nodes = new Set(doc.getRoot().listNodes().map((n) => n.getName()));
  const mats = new Set(doc.getRoot().listMaterials().map((m) => m.getName()));
  for (const n of model.category.required_nodes) if (!nodes.has(n)) fail(`required node ${n} missing`);
  for (const s of Object.keys(model.category.sockets ?? {})) if (!nodes.has(s)) fail(`socket ${s} missing`);
  for (const m of model.category.required_materials) if (!mats.has(m)) fail(`required material ${m} missing`);

  const report = { id, ok: failures.length === 0, failures, triangles: tris.length, size: b.size, paletteShare };
  if (writeMeta && existsSync(metaPath(model))) updateMetaCheck(model, report);
  return report;
}

export function printReport(r) {
  const head = `${r.ok ? 'PASS' : 'FAIL'} ${r.id}: ${r.triangles} tris, ${r.size.map((x) => x.toFixed(2)).join(' x ')} m, palette ${(r.paletteShare * 100).toFixed(1)}%`;
  console.log([head, ...r.failures.map((f) => `     - ${f}`)].join('\n'));
}
