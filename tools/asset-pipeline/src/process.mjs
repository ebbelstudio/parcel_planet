// Stage 4: post-processing of a raw glb from Tripo (tripo_fit.glb) or Meshy (meshy.glb) (replaces the Blender step of the spec).
// Scale to target size, pivot bottom centre, front +Z, flat normals, texture snapped to the
// palette at 512 px, firm colour materials, movable parts and sockets as named nodes.
import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { Document } from '@gltf-transform/core';
import sharp from 'sharp';
import { MODELS_DIR, RAW_DIR, loadModel, loadStyle } from './config.mjs';
import { bbox, collectTriangles, connectedComponents, io, sampleTexture, trisPoints } from './mesh.mjs';
import { Palette } from './palette.mjs';
import { writeMeta } from './meta.mjs';

const AXES = { x: 0, y: 1, z: 2 };

export function outputPath(model) {
  const v = String(model.version ?? 1).padStart(2, '0');
  return join(MODELS_DIR, model.id.split('_')[0], `${model.id}_v${v}.glb`);
}

/**
 * Where processing writes its result. Rigged categories (figures) get their game file
 * from the rig stage (pp-assets rig, then clips), so processing keeps the unrigged
 * model in assets/raw/<id>/static.glb as the input of the rigging.
 */
export function processedPath(model) {
  return model.category.rigged ? join(RAW_DIR, model.id, 'static.glb') : outputPath(model);
}

const srgbToLinear = (c) => (c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;

/**
 * Per-axis scale factors. "x"/"y"/"z": uniform, that axis matches the target.
 * "box": every given axis matches its target; axes without a target take the geometric
 * mean of the others, so a chunky Meshy model is squeezed onto its grid footprint.
 * "within": uniform; the model fits inside the given sizes and fills at least one of them
 * (terminal equipment on 8 m slots, Keith 07.12.2026).
 */
export function fitScale(size, target, fitAxis) {
  if (fitAxis === 'box') {
    const given = [0, 1, 2].filter((k) => target[k]);
    if (!given.length) throw new Error('fit_axis box needs at least one target size');
    const mean = Math.exp(given.reduce((a, k) => a + Math.log(target[k] / size[k]), 0) / given.length);
    return [0, 1, 2].map((k) => (target[k] ? target[k] / size[k] : mean));
  }
  if (fitAxis === 'within') {
    // uniform scale so the model fits inside its grid footprint and touches it on one axis
    const given = [0, 1, 2].filter((k) => target[k]);
    if (!given.length) throw new Error('fit_axis within needs at least one target size');
    const s = Math.min(...given.map((k) => target[k] / size[k]));
    return [s, s, s];
  }
  const k = AXES[fitAxis];
  if (k === undefined || !target[k]) throw new Error(`bad fit_axis '${fitAxis}'`);
  const s = target[k] / size[k];
  return [s, s, s];
}

function rotateY(p, deg) {
  if (!deg) return p;
  const a = (deg * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
  return [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]];
}

/** Picks the four wheels: low, wheel-shaped components nearest to the four bottom corners. */
export function findWheels(components, box) {
  const corners = { wheel_fl: [1, 1], wheel_fr: [-1, 1], wheel_rl: [1, -1], wheel_rr: [-1, -1] };
  const candidates = components
    .map((tris) => ({ tris, b: bbox(trisPoints(tris)) }))
    .filter(({ b }) => b.center[1] < box.min[1] + 0.35 * box.size[1] && b.size[0] < 0.4 * box.size[0] && b.size[2] < 0.4 * box.size[2]);
  const wheels = {};
  for (const [name, [sx, sz]] of Object.entries(corners)) {
    // front is +Z; "left" is the driver's left, i.e. +X when looking along +Z
    const fits = candidates.filter(({ b }) => Math.sign(b.center[0] - box.center[0]) === sx && Math.sign(b.center[2] - box.center[2]) === sz);
    fits.sort((a, b) => b.tris.length - a.tris.length);
    if (fits[0]) wheels[name] = fits[0];
  }
  return wheels;
}

/** Palette colours a tyre is painted in. */
const TYRE_COLORS = ['shadow', 'asphalt', 'roof_slate'];

/**
 * Wheels of a welded model for the corners `found` does not have: per corner the dark
 * faces near the ground on the outer third of the width, taken around the axle that
 * lies furthest out, one wheel diameter long.
 */
export function cutWheels(faces, box, found = {}) {
  const corners = { wheel_fl: [1, 1], wheel_fr: [-1, 1], wheel_rl: [1, -1], wheel_rr: [-1, -1] };
  const centre = (f) => [0, 1, 2].map((k) => (f.p[0][k] + f.p[1][k] + f.p[2][k]) / 3);
  const low = faces.filter((f) => f.dark && centre(f)[1] < box.min[1] + 0.3 * box.size[1]);
  const wheels = {};
  for (const [name, [sx, sz]] of Object.entries(corners)) {
    if (found[name]) continue;
    const side = low.filter((f) => {
      const c = centre(f);
      return (c[0] - box.center[0]) * sx > box.size[0] / 6 && (c[2] - box.center[2]) * sz > 0;
    });
    if (side.length < 4) continue;
    const top = Math.max(...side.flatMap((f) => f.p.map((p) => p[1])));
    const diameter = top - box.min[1];
    const outer = Math.max(...side.map((f) => (centre(f)[2] - box.center[2]) * sz));
    const tris = side.filter((f) => outer - (centre(f)[2] - box.center[2]) * sz <= diameter);
    if (tris.length >= 4) wheels[name] = { tris, b: bbox(trisPoints(tris)) };
  }
  return wheels;
}

export async function processModel(id, { rotateY: rotateOverride } = {}) {
  const style = loadStyle();
  const model = loadModel(id);
  // Procedural models (flowers) are built in code, not from a Meshy raw model.
  if (model.procedural) {
    const { buildProcedural } = await import('./procedural.mjs');
    const out = outputPath(model);
    await buildProcedural(model, out);
    writeMeta(model, { rotate_y_deg: 0, scale: [1, 1, 1] });
    return out;
  }
  const palette = Palette.load();
  // A Tripo model fitted to its budget (tripo-fit) is newer than any Meshy raw model.
  const fitted = join(RAW_DIR, id, 'tripo_fit.glb');
  const rawPath = existsSync(fitted) ? fitted : join(RAW_DIR, id, 'meshy.glb');
  if (!existsSync(rawPath)) throw new Error(`${id}: no raw model at ${rawPath}`);
  const src = await io().read(rawPath);
  const { tris, textures } = await collectTriangles(src);

  // --- orientation and scale -------------------------------------------------
  let rot = Number.isFinite(rotateOverride) ? rotateOverride : (model.rotate_y_deg ?? 0);
  let pts = tris.map((t) => t.p.map((p) => rotateY(p, rot)));
  let box = bbox(pts.flat());
  // Long horizontal axis must lie along Z when the target says so (vehicles, belts).
  const [tx, , tz] = model.size_m;
  if (tx && tz && tz > tx * 1.2 && box.size[0] > box.size[2] * 1.2) {
    rot += 90;
    pts = pts.map((tri) => tri.map((p) => rotateY(p, 90)));
    box = bbox(pts.flat());
  }
  // Box fit with both footprint axes given: take the quarter turn that needs less squeezing.
  if (model.fit_axis === 'box' && tx && tz && !Number.isFinite(rotateOverride) && model.rotate_y_deg === undefined) {
    const stretch = (sc) => Math.max(...sc) / Math.min(...sc);
    const turned = [box.size[2], box.size[1], box.size[0]];
    if (stretch(fitScale(turned, model.size_m, 'box')) < stretch(fitScale(box.size, model.size_m, 'box')) - 1e-9) {
      rot += 90;
      pts = pts.map((tri) => tri.map((p) => rotateY(p, 90)));
      box = bbox(pts.flat());
    }
  }
  const s = fitScale(box.size, model.size_m, model.fit_axis);
  pts = pts.map((tri) => tri.map((p) => [(p[0] - box.center[0]) * s[0], (p[1] - box.min[1]) * s[1], (p[2] - box.center[2]) * s[2]]));
  box = bbox(pts.flat());

  // --- texture: resize to 512 px and snap to palette ---------------------------
  const srcMat = tris.find((t) => textures.get(t.material))?.material;
  const srcImg = srcMat ? textures.get(srcMat) : null;
  // long models spread the texture over many metres and may ask for a larger one
  const size = model.texture_size ?? style.post.texture_size;
  let snapped = null, png = null;
  if (srcImg) {
    const { data, info } = await sharp(srcImg.data, { raw: { width: srcImg.width, height: srcImg.height, channels: srcImg.channels } })
      .resize(size, size, { kernel: 'lanczos3' })
      .removeAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
    palette.snapPixels(data, info.channels);
    remapColors(data, info.channels, palette, model.palette_remap);
    snapped = { data, width: info.width, height: info.height, channels: info.channels };
    png = await sharp(data, { raw: { width: info.width, height: info.height, channels: info.channels } }).png({ palette: false }).toBuffer();
  }

  // --- per-face slot: base or one of the firm colours ---------------------------
  const firmByPalette = new Map(Object.entries(model.firm_colors ?? {}).map(([slot, colorId]) => [palette.byId.get(colorId), slot]));
  const faces = tris.map((t, i) => {
    let slot = 'base', dark = false;
    if (snapped && t.uv) {
      const u = (t.uv[0][0] + t.uv[1][0] + t.uv[2][0]) / 3, v = (t.uv[0][1] + t.uv[1][1] + t.uv[2][1]) / 3;
      const [r, g, b] = sampleTexture(snapped, u, v);
      const nearest = palette.nearest(r, g, b);
      slot = firmByPalette.get(nearest) ?? 'base';
      dark = TYRE_COLORS.includes(palette.colors[nearest].id);
    }
    return { p: pts[i], uv: t.uv, slot, dark };
  });

  // --- terraced houses: flat party walls on both sides -------------------------
  // Meshy never makes the side walls truly flat, so a row would show gaps. The side
  // silhouette is sampled in height bands and closed with flat quads at x = ±width/2,
  // coloured like the wall faces nearest to that side (Keith 07.12.2026: wall to wall).
  if (model.terraced) faces.push(...partyWalls(faces, box, snapped, palette, model));

  // --- movable parts -----------------------------------------------------------
  const parts = new Map([['body', faces]]);
  const pivots = new Map([['body', [0, 0, 0]]]);
  if (model.category.required_nodes.some((n) => n.startsWith('wheel_'))) {
    const wheels = findWheels(connectedComponents(faces), box);
    // Tripo welds the wheels to the body: cut the dark low faces at each corner instead.
    for (const [name, w] of Object.entries(cutWheels(faces, box, wheels))) wheels[name] = w;
    const taken = new Set();
    for (const [name, w] of Object.entries(wheels)) {
      w.tris.forEach((t) => taken.add(t));
      parts.set(name, w.tris);
      pivots.set(name, w.b.center);
    }
    parts.set('body', faces.filter((f) => !taken.has(f)));
    // Vehicle pivot: midway between the axles on the ground.
    const zs = Object.values(wheels).map((w) => w.b.center[2]);
    if (zs.length === 4) {
      const mid = (Math.min(...zs) + Math.max(...zs)) / 2;
      for (const tri of faces) for (const p of tri.p) p[2] -= mid;
      for (const [k, c] of pivots) if (k !== 'body') pivots.set(k, [c[0], c[1], c[2] - mid]);
    }
  }

  // --- build the output document -------------------------------------------------
  const doc = new Document();
  const srcAsset = src.getRoot().getAsset();
  // Meshy may embed identifiers in the file; its terms forbid removing them, so carry them over.
  const asset = doc.getRoot().getAsset();
  if (srcAsset.copyright) asset.copyright = srcAsset.copyright;
  if (srcAsset.extras) asset.extras = srcAsset.extras;
  asset.generator = `parcel-planet-asset-pipeline (source: ${srcAsset.generator ?? 'unknown'})`;
  doc.getRoot().setExtras({ ...src.getRoot().getExtras(), pp_asset_id: model.id });

  const buffer = doc.createBuffer();
  const materials = {};
  const base = doc.createMaterial('base').setRoughnessFactor(style.post.roughness).setMetallicFactor(style.post.metallic);
  if (png) base.setBaseColorTexture(doc.createTexture('base_color').setImage(png).setMimeType('image/png'));
  materials.base = base;
  for (const [slot, colorId] of Object.entries(model.firm_colors ?? {})) {
    const [r, g, b] = palette.colors[palette.byId.get(colorId)].rgb;
    materials[slot] = doc.createMaterial(slot)
      .setBaseColorFactor([srgbToLinear(r), srgbToLinear(g), srgbToLinear(b), 1])
      .setRoughnessFactor(style.post.roughness)
      .setMetallicFactor(style.post.metallic);
  }
  for (const f of faces) {
    if (!f.color || materials[f.slot]) continue;
    const [r, g, b] = palette.colors[palette.byId.get(f.color)].rgb;
    materials[f.slot] = doc.createMaterial(f.slot)
      .setBaseColorFactor([srgbToLinear(r), srgbToLinear(g), srgbToLinear(b), 1])
      .setRoughnessFactor(style.post.roughness)
      .setMetallicFactor(style.post.metallic);
  }
  // Required firm materials exist even when no face uses them yet (runtime may still tint).
  for (const slot of model.category.required_materials) {
    materials[slot] ??= doc.createMaterial(slot).setRoughnessFactor(style.post.roughness).setMetallicFactor(style.post.metallic);
  }

  const root = doc.createNode(model.id);
  doc.createScene(model.id).addChild(root);
  for (const [name, partFaces] of parts) {
    const pivot = pivots.get(name);
    const mesh = doc.createMesh(name);
    for (const slot of Object.keys(materials)) {
      const fs = partFaces.filter((f) => f.slot === slot);
      if (!fs.length) continue;
      const pos = new Float32Array(fs.length * 9), nrm = new Float32Array(fs.length * 9);
      const uv = slot === 'base' && png ? new Float32Array(fs.length * 6) : null;
      fs.forEach((f, i) => {
        const [a, b, c] = f.p.map((p) => [p[0] - pivot[0], p[1] - pivot[1], p[2] - pivot[2]]);
        const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        const n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        const len = Math.hypot(...n) || 1;
        [a, b, c].forEach((p, k) => {
          pos.set(p, i * 9 + k * 3);
          nrm.set(n.map((x) => x / len), i * 9 + k * 3);
          if (uv) uv.set(f.uv[k], i * 6 + k * 2);
        });
      });
      const prim = doc.createPrimitive()
        .setMaterial(materials[slot])
        .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(pos).setBuffer(buffer))
        .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(nrm).setBuffer(buffer));
      if (uv) prim.setAttribute('TEXCOORD_0', doc.createAccessor().setType('VEC2').setArray(uv).setBuffer(buffer));
      mesh.addPrimitive(prim);
    }
    root.addChild(doc.createNode(name).setMesh(mesh).setTranslation(pivot));
  }
  // Sockets: positions given as fractions of the final bounding box (x,z in -0.5..0.5, y in 0..1).
  const fb = bbox(faces.flatMap((f) => f.p));
  for (const [name, [fx, fy, fz]] of Object.entries(model.category.sockets ?? {})) {
    root.addChild(doc.createNode(name).setTranslation([fb.center[0] + fx * fb.size[0], fb.min[1] + fy * fb.size[1], fb.center[2] + fz * fb.size[2]]));
  }

  const out = processedPath(model);
  mkdirSync(join(out, '..'), { recursive: true });
  await io().write(out, doc);
  // fill the background between UV islands, else filtering shows it as a seam on every edge
  if (png) await (await import('./dilate.mjs')).dilateFile(out);
  writeMeta(model, { rotate_y_deg: rot, scale: s });
  console.log(`[${id}] wrote ${out.slice(MODELS_DIR.length - 'assets/models'.length)} (${faces.length} triangles, ${parts.size} parts)`);
  return out;
}

/**
 * Per-model fix for colours Meshy keeps getting wrong (e.g. white walls textured slate grey):
 * `palette_remap: { "roof_slate": "plaster_cream" }` swaps whole palette colours after snapping.
 */
export function remapColors(data, channels, palette, remap = {}) {
  const pairs = Object.entries(remap).map(([from, to]) => {
    const [a, b] = [from, to].map((id) => {
      const i = palette.byId.get(id);
      if (i === undefined) throw new Error(`palette_remap: unknown colour '${id}'`);
      return palette.colors[i].rgb;
    });
    return [a, b];
  });
  if (!pairs.length) return;
  for (let p = 0; p < data.length; p += channels) {
    for (const [a, b] of pairs) {
      if (data[p] === a[0] && data[p + 1] === a[1] && data[p + 2] === a[2]) {
        data[p] = b[0], data[p + 1] = b[1], data[p + 2] = b[2];
        break;
      }
    }
  }
}

/**
 * Flat party walls for terraced houses: for each of `bands` height bands, a quad from the
 * front-most to the back-most geometry in that band, on both side planes. Colour: the most
 * common palette colour of faces within 15 % of the width from that side.
 */
export function partyWalls(faces, box, snapped, palette, model, bands = 24) {
  const half = model.size_m[0] / 2;
  const out = [];
  for (const side of [1, -1]) {
    const x = side * half;
    const votes = new Map();
    for (const f of faces) {
      const cx = (f.p[0][0] + f.p[1][0] + f.p[2][0]) / 3;
      if (side * cx < half * 0.7 || !snapped || !f.uv) continue;
      const u = (f.uv[0][0] + f.uv[1][0] + f.uv[2][0]) / 3, v = (f.uv[0][1] + f.uv[1][1] + f.uv[2][1]) / 3;
      const k = palette.nearest(...sampleTexture(snapped, u, v));
      votes.set(k, (votes.get(k) ?? 0) + 1);
    }
    const best = [...votes].sort((a, b) => b[1] - a[1])[0];
    const color = best ? palette.colors[best[0]].id : 'plaster_cream';
    const slot = `party_wall_${side > 0 ? 'left' : 'right'}`;
    const h = box.size[1] / bands;
    for (let i = 0; i < bands; i++) {
      const y0 = box.min[1] + i * h, y1 = y0 + h;
      // triangles overlapping the band (large wall triangles often have no vertex inside it)
      const zs = faces
        .filter((f) => Math.min(...f.p.map((p) => p[1])) <= y1 && Math.max(...f.p.map((p) => p[1])) >= y0)
        .flatMap((f) => f.p.map((p) => p[2]));
      if (!zs.length) continue;
      const z0 = Math.min(...zs), z1 = Math.max(...zs);
      const a = [x, y0, z0], b = [x, y0, z1], c = [x, y1, z1], d = [x, y1, z0];
      // wind so the normal points away from the house (+x on the left side)
      const quad = side > 0 ? [[a, d, c], [a, c, b]] : [[a, b, c], [a, c, d]];
      for (const p of quad) out.push({ p, uv: null, slot, color });
    }
  }
  return out;
}
