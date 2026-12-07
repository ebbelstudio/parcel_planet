// Geometry helpers shared by processing, checks and rendering:
// world-space triangle soups, bounding boxes, texture sampling, connected components.
import { NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import sharp from 'sharp';

export const io = () => new NodeIO().registerExtensions(ALL_EXTENSIONS);

function mat4MulVec(m, x, y, z) {
  return [
    m[0] * x + m[4] * y + m[8] * z + m[12],
    m[1] * x + m[5] * y + m[9] * z + m[13],
    m[2] * x + m[6] * y + m[10] * z + m[14],
  ];
}

/** Decoded base colour image of a material, or null. */
export async function decodeTexture(texture) {
  if (!texture) return null;
  const { data, info } = await sharp(Buffer.from(texture.getImage())).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  return { data, width: info.width, height: info.height, channels: info.channels };
}

export function sampleTexture(img, u, v) {
  const x = Math.min(img.width - 1, Math.max(0, Math.floor((u - Math.floor(u)) * img.width)));
  const y = Math.min(img.height - 1, Math.max(0, Math.floor((v - Math.floor(v)) * img.height)));
  const p = (y * img.width + x) * img.channels;
  return [img.data[p], img.data[p + 1], img.data[p + 2]];
}

/**
 * Collects every triangle of the default scene in world space.
 * Returns { tris: [{ p: [[x,y,z]x3], uv: [[u,v]x3]|null, material, node }], textures: Map<material, img> }.
 */
export async function collectTriangles(doc) {
  const scene = doc.getRoot().getDefaultScene() ?? doc.getRoot().listScenes()[0];
  const tris = [];
  const textures = new Map();
  const visit = async (node) => {
    const mesh = node.getMesh();
    if (mesh) {
      const m = node.getWorldMatrix();
      for (const prim of mesh.listPrimitives()) {
        const pos = prim.getAttribute('POSITION');
        const uvA = prim.getAttribute('TEXCOORD_0');
        const idx = prim.getIndices();
        const material = prim.getMaterial();
        if (material && !textures.has(material)) textures.set(material, await decodeTexture(material.getBaseColorTexture()));
        const count = idx ? idx.getCount() : pos.getCount();
        const at = (i) => (idx ? idx.getScalar(i) : i);
        const v = [0, 0, 0], t = [0, 0];
        for (let i = 0; i + 2 < count; i += 3) {
          const p = [], uv = uvA ? [] : null;
          for (let k = 0; k < 3; k++) {
            const vi = at(i + k);
            pos.getElement(vi, v);
            p.push(mat4MulVec(m, v[0], v[1], v[2]));
            if (uvA) uv.push(uvA.getElement(vi, t).slice());
          }
          tris.push({ p, uv, material, node: node.getName() });
        }
      }
    }
    for (const child of node.listChildren()) await visit(child);
  };
  for (const n of scene.listChildren()) await visit(n);
  return { tris, textures };
}

export function bbox(points) {
  const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  for (const q of points) for (let k = 0; k < 3; k++) (min[k] = Math.min(min[k], q[k])), (max[k] = Math.max(max[k], q[k]));
  return { min, max, size: [0, 1, 2].map((k) => max[k] - min[k]), center: [0, 1, 2].map((k) => (min[k] + max[k]) / 2) };
}

export const trisPoints = (tris) => tris.flatMap((t) => t.p);

/** Face colour: texture at the UV centroid, else material base colour factor (sRGB 0-255). */
/** Alpha at (u,v), 255 for textures without an alpha channel. */
export function sampleAlpha(img, u, v) {
  if (img.channels < 4) return 255;
  const x = Math.min(img.width - 1, Math.max(0, Math.floor((u - Math.floor(u)) * img.width)));
  const y = Math.min(img.height - 1, Math.max(0, Math.floor((v - Math.floor(v)) * img.height)));
  return img.data[(y * img.width + x) * img.channels + 3];
}

export function faceColor(tri, textures) {
  const img = textures.get(tri.material);
  if (img && tri.uv) {
    const u = (tri.uv[0][0] + tri.uv[1][0] + tri.uv[2][0]) / 3;
    const v = (tri.uv[0][1] + tri.uv[1][1] + tri.uv[2][1]) / 3;
    return sampleTexture(img, u, v);
  }
  const f = tri.material?.getBaseColorFactor() ?? [0.8, 0.8, 0.8, 1];
  return f.slice(0, 3).map((c) => Math.round(255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055)));
}

/** Groups triangles into connected components by shared (quantized) vertex positions. */
export function connectedComponents(tris, eps = 1e-4) {
  const parent = tris.map((_, i) => i);
  const find = (i) => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  const owner = new Map();
  tris.forEach((t, i) => {
    for (const q of t.p) {
      const key = q.map((c) => Math.round(c / eps)).join(',');
      const o = owner.get(key);
      if (o === undefined) owner.set(key, i);
      else parent[find(i)] = find(o);
    }
  });
  const groups = new Map();
  tris.forEach((t, i) => {
    const r = find(i);
    if (!groups.has(r)) groups.set(r, []);
    groups.get(r).push(t);
  });
  return [...groups.values()];
}
