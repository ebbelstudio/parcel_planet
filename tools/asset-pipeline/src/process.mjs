// Stage 4: post-processing of a raw Meshy glb (replaces the Blender step of the spec).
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

const srgbToLinear = (c) => (c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;

/**
 * Per-axis scale factors. "x"/"y"/"z": uniform, that axis matches the target.
 * "box": every given axis matches its target; axes without a target take the geometric
 * mean of the others, so a chunky Meshy model is squeezed onto its grid footprint.
 */
export function fitScale(size, target, fitAxis) {
  if (fitAxis === 'box') {
    const given = [0, 1, 2].filter((k) => target[k]);
    if (!given.length) throw new Error('fit_axis box needs at least one target size');
    const mean = Math.exp(given.reduce((a, k) => a + Math.log(target[k] / size[k]), 0) / given.length);
    return [0, 1, 2].map((k) => (target[k] ? target[k] / size[k] : mean));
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

export async function processModel(id, { rotateY: rotateOverride } = {}) {
  const style = loadStyle();
  const model = loadModel(id);
  const palette = Palette.load();
  const rawPath = join(RAW_DIR, id, 'meshy.glb');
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

  // Stackable items get exactly flat caps: vertices close to the top or bottom are pressed
  // onto it, so rounded Meshy edges do not leave gaps or bumps in a stack.
  if (model.stackable) {
    const band = style.post.stack_cap_band * box.size[1];
    const ny = (tri) => {
      const [a, b, c] = tri;
      const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
      const n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
      return n[1] / (Math.hypot(...n) || 1);
    };
    // UV centroids of the faces that already looked up or down before flattening
    const caps = pts
      .map((tri, i) => ({ i, ny: ny(tri), cx: (tri[0][0] + tri[1][0] + tri[2][0]) / 3, cz: (tri[0][2] + tri[1][2] + tri[2][2]) / 3 }))
      .filter((c) => Math.abs(c.ny) > 0.9 && tris[c.i].uv);
    const wasCap = new Set(caps.map((c) => c.i));
    pts.forEach((tri, i) => {
      for (const p of tri) {
        if (p[1] > box.max[1] - band) p[1] = box.max[1];
        else if (p[1] < box.min[1] + band) p[1] = box.min[1];
      }
      // A former bevel triangle now lies in the cap; give it one flat colour (its UV centroid)
      // instead of a stretched band of the side texture.
      const inCap = tri.every((p) => p[1] === box.max[1]) || tri.every((p) => p[1] === box.min[1]);
      if (inCap && tris[i].uv && !wasCap.has(i)) {
        // take the colour of the nearest face that was already part of the cap
        const up = tri[0][1] === box.max[1];
        const cx = (tri[0][0] + tri[1][0] + tri[2][0]) / 3, cz = (tri[0][2] + tri[1][2] + tri[2][2]) / 3;
        let best = null, bd = Infinity;
        for (const c of caps) {
          if ((c.ny > 0) !== up) continue;
          const d = (c.cx - cx) ** 2 + (c.cz - cz) ** 2;
          if (d < bd) (bd = d), (best = c);
        }
        const src = tris[best ? best.i : i].uv;
        const uv = [0, 1].map((k) => (src[0][k] + src[1][k] + src[2][k]) / 3);
        tris[i].uv = [uv, uv.slice(), uv.slice()];
      }
    });
  }

  // --- texture: resize to 512 px and snap to palette ---------------------------
  const srcMat = tris.find((t) => textures.get(t.material))?.material;
  const srcImg = srcMat ? textures.get(srcMat) : null;
  const size = style.post.texture_size;
  let snapped = null, png = null;
  if (srcImg) {
    const { data, info } = await sharp(srcImg.data, { raw: { width: srcImg.width, height: srcImg.height, channels: srcImg.channels } })
      .resize(size, size, { kernel: 'lanczos3' })
      .removeAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
    palette.snapPixels(data, info.channels);
    snapped = { data, width: info.width, height: info.height, channels: info.channels };
    png = await sharp(data, { raw: { width: info.width, height: info.height, channels: info.channels } }).png({ palette: false }).toBuffer();
  }

  // --- per-face slot: base or one of the firm colours ---------------------------
  const firmByPalette = new Map(Object.entries(model.firm_colors ?? {}).map(([slot, colorId]) => [palette.byId.get(colorId), slot]));
  const faces = tris.map((t, i) => {
    let slot = 'base';
    if (snapped && t.uv) {
      const u = (t.uv[0][0] + t.uv[1][0] + t.uv[2][0]) / 3, v = (t.uv[0][1] + t.uv[1][1] + t.uv[2][1]) / 3;
      const [r, g, b] = sampleTexture(snapped, u, v);
      slot = firmByPalette.get(palette.nearest(r, g, b)) ?? 'base';
    }
    return { p: pts[i], uv: t.uv, slot };
  });

  // --- movable parts -----------------------------------------------------------
  const parts = new Map([['body', faces]]);
  const pivots = new Map([['body', [0, 0, 0]]]);
  if (model.category.required_nodes.some((n) => n.startsWith('wheel_'))) {
    const wheels = findWheels(connectedComponents(faces), box);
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

  const out = outputPath(model);
  mkdirSync(join(out, '..'), { recursive: true });
  await io().write(out, doc);
  writeMeta(model, { rotate_y_deg: rot, scale: s });
  console.log(`[${id}] wrote ${out.slice(MODELS_DIR.length - 'assets/models'.length)} (${faces.length} triangles, ${parts.size} parts)`);
  return out;
}
