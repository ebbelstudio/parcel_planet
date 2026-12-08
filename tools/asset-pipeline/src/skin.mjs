// Skinned figures without an engine: sample a clip at a time, pose the skeleton and
// skin the mesh into a plain triangle soup for the software renderer (animation gallery,
// checks of rigs and carried-over clips).
import { decodeTexture } from './mesh.mjs';

const lerp = (a, b, f) => a.map((x, i) => x + (b[i] - x) * f);

function slerp(a, b, f) {
  let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
  const s = d < 0 ? -1 : 1;
  d *= s;
  if (d > 0.9995) {
    const q = a.map((x, i) => x + (s * b[i] - x) * f);
    const n = Math.hypot(...q);
    return q.map((x) => x / n);
  }
  const th = Math.acos(d), sn = Math.sin(th);
  const wa = Math.sin((1 - f) * th) / sn, wb = (s * Math.sin(f * th)) / sn;
  return a.map((x, i) => wa * x + wb * b[i]);
}

/** Value of an animation sampler at time t (LINEAR and STEP; CUBICSPLINE uses its values). */
export function sampleAt(sampler, path, t) {
  const input = sampler.getInput(), output = sampler.getOutput();
  const n = input.getCount();
  const size = output.getElementSize();
  const cubic = sampler.getInterpolation() === 'CUBICSPLINE';
  const value = (i) => output.getElement(cubic ? i * 3 + 1 : i, new Array(size));
  const time = (i) => input.getScalar(i);
  if (t <= time(0)) return value(0);
  if (t >= time(n - 1)) return value(n - 1);
  let i = 0;
  while (i + 1 < n && time(i + 1) < t) i++;
  if (sampler.getInterpolation() === 'STEP') return value(i);
  const f = (t - time(i)) / (time(i + 1) - time(i));
  return path === 'rotation' ? slerp(value(i), value(i + 1), f) : lerp(value(i), value(i + 1), f);
}

/** Length of a clip in seconds. */
export const clipLength = (anim) => Math.max(...anim.listSamplers().map((s) => s.getInput().getMax([])[0]));

/** Sets the joints of a document to the pose of `anim` at time t (in place). */
export function applyPose(anim, t) {
  for (const ch of anim.listChannels()) {
    const node = ch.getTargetNode(), path = ch.getTargetPath();
    const v = sampleAt(ch.getSampler(), path, t);
    if (path === 'rotation') node.setRotation(v);
    else if (path === 'translation') node.setTranslation(v);
    else if (path === 'scale') node.setScale(v);
  }
}

function mul(a, b) {
  const o = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
  return o;
}

const xform = (m, v) => [
  m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12],
  m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13],
  m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14],
];

/** Triangles of every skinned mesh in its current pose, in the format of collectTriangles. */
export async function skinnedTriangles(doc) {
  const tris = [], textures = new Map();
  for (const node of doc.getRoot().listNodes()) {
    const skin = node.getSkin(), mesh = node.getMesh();
    if (!skin || !mesh) continue;
    const joints = skin.listJoints();
    const ibm = skin.getInverseBindMatrices();
    const mats = joints.map((j, i) => mul(j.getWorldMatrix(), ibm.getElement(i, new Array(16))));
    for (const prim of mesh.listPrimitives()) {
      const pos = prim.getAttribute('POSITION'), uvA = prim.getAttribute('TEXCOORD_0');
      const J = prim.getAttribute('JOINTS_0'), W = prim.getAttribute('WEIGHTS_0');
      const material = prim.getMaterial();
      if (material && !textures.has(material)) textures.set(material, await decodeTexture(material.getBaseColorTexture()));
      const skinned = [];
      const v = [0, 0, 0], j = [0, 0, 0, 0], w = [0, 0, 0, 0];
      for (let i = 0; i < pos.getCount(); i++) {
        pos.getElement(i, v); J.getElement(i, j); W.getElement(i, w);
        const out = [0, 0, 0];
        for (let k = 0; k < 4; k++) {
          if (!w[k]) continue;
          const p = xform(mats[j[k]], v);
          out[0] += w[k] * p[0]; out[1] += w[k] * p[1]; out[2] += w[k] * p[2];
        }
        skinned.push(out);
      }
      const idx = prim.getIndices();
      const count = idx ? idx.getCount() : pos.getCount();
      const at = (i) => (idx ? idx.getScalar(i) : i);
      for (let i = 0; i + 2 < count; i += 3) {
        const ids = [at(i), at(i + 1), at(i + 2)];
        tris.push({
          p: ids.map((k) => skinned[k]),
          uv: uvA ? ids.map((k) => uvA.getElement(k, [0, 0])) : null,
          material,
          node: node.getName(),
        });
      }
    }
  }
  return { tris, textures };
}
