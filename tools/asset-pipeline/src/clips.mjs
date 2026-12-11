// Clips and game files of rigged figures (docs/specs/animation.md, "Figuren").
//   assets/models/chr/<id>_vNN.glb  each figure with its skeleton, no clips
//   assets/anim/chr/clips.glb       the skeleton of the reference figure with every clip of
//                                   assets/pipeline/animation.json, shared by all figures
//   assets/anim/chr/clips.json      length, loop, walking speed, hip heights
// All figures share one skeleton template: a clip turns the same bone names everywhere and
// bone lengths stay those of the figure. The hips carry the reference height curve; the game
// lifts or lowers each figure by its own hip height minus the reference (lift_m).
import { copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { dedup, prune, resample } from '@gltf-transform/functions';
import { REPO, RAW_DIR, loadModel, loadStyle } from './config.mjs';
import { bbox, collectTriangles, io, trisPoints } from './mesh.mjs';
import { loadAnimationPlan } from './rig.mjs';
import { outputPath, processedPath } from './process.mjs';
import { applyPose, skinnedTriangles } from './skin.mjs';
import { poseFigure } from './animsheet.mjs';

export const ANIM_DIR = join(REPO, 'assets/anim/chr');
const HIPS = 'mixamorig:Hips';
const ARMATURE = 'Armature';
const FEET = ['mixamorig:LeftToeBase', 'mixamorig:RightToeBase'];

const hipsOf = (doc) => doc.getRoot().listNodes().find((n) => n.getName() === HIPS);
const clipLength = (a) => Math.max(...a.listSamplers().map((s) => s.getInput().getMax([])[0]));
/** Meshy names a clip in its files by the library key, with only letters, digits and _. */
const keyOf = (clip) => clip.key.replace(/[^A-Za-z0-9_]/g, '_').replace(/^(\d)/, '_$1');

/** Source clips of the reference figure by Meshy key. */
async function referenceClips(plan) {
  const dir = join(RAW_DIR, plan.reference, 'rig');
  const clips = new Map();
  for (const f of readdirSync(dir).filter((f) => /^library_\d+\.glb$/.test(f))) {
    const doc = await io().read(join(dir, f));
    for (const a of doc.getRoot().listAnimations()) clips.set(a.getName(), { doc, anim: a });
  }
  return clips;
}

/**
 * Walking speed of a clip in m/s: the foot on the ground slides backwards under the hips
 * as fast as the figure walks. Median speed of the lower foot over the clip.
 */
export function walkingSpeed(doc, anim, samples = 120) {
  const feet = FEET.map((n) => doc.getRoot().listNodes().find((x) => x.getName() === n));
  const hips = hipsOf(doc);
  const T = clipLength(anim);
  const speeds = [];
  let prev = null;
  for (let i = 0; i <= samples; i++) {
    applyPose(anim, (T * i) / samples);
    // relative to the hips, so clips with and without travel measure the same
    const h = hips.getWorldTranslation();
    const p = feet.map((f) => f.getWorldTranslation()).map((q) => [q[0] - h[0], q[1], q[2] - h[2]]);
    if (prev) {
      const k = p[0][1] < p[1][1] ? 0 : 1;
      speeds.push(Math.hypot(p[k][0] - prev[k][0], p[k][2] - prev[k][2]) / (T / samples));
    }
    prev = p;
  }
  speeds.sort((a, b) => a - b);
  return speeds[Math.floor(speeds.length / 2)];
}

const qmul = (a, b) => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
  a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
  a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
];
const qrot = (q, v) => qmul(qmul(q, [...v, 0]), [-q[0], -q[1], -q[2], q[3]]).slice(0, 3);
const qinv = (q) => [-q[0], -q[1], -q[2], q[3]];

/**
 * The hips are the only animated bone whose parent (the armature) can differ between files:
 * Meshy's library files turn the armature 90 degrees (Z up). Hips keys are moved from the
 * source parent frame into the target parent frame (both parents: rotation only).
 */
function toTargetFrame(srcHips, dstHips, path, out) {
  const parentRot = (n) => n.getParentNode()?.getRotation() ?? [0, 0, 0, 1];
  const q = qmul(qinv(parentRot(dstHips)), parentRot(srcHips));
  if (Math.abs(q[3]) > 1 - 1e-9) return;
  const size = path === 'rotation' ? 4 : 3;
  for (let i = 0; i < out.length; i += size) {
    const v = Array.from(out.slice(i, i + size));
    const w = path === 'rotation' ? qmul(q, v) : qrot(q, v);
    for (let k = 0; k < size; k++) out[i + k] = w[k];
  }
}

/** Copies one clip onto `doc` as animation `name`: rotations, and the hips translation. */
export function transferClip(doc, src, name, { inPlace = false } = {}) {
  const byName = new Map(doc.getRoot().listNodes().map((n) => [n.getName(), n]));
  const buffer = doc.getRoot().listBuffers()[0];
  const anim = doc.createAnimation(name);
  for (const ch of src.listChannels()) {
    const path = ch.getTargetPath();
    const target = byName.get(ch.getTargetNode().getName());
    if (!target) continue;
    if (path !== 'rotation' && !(path === 'translation' && target.getName() === HIPS)) continue;
    const s = ch.getSampler();
    const input = s.getInput().getArray().slice();
    const output = s.getOutput().getArray().slice();
    if (target.getName() === HIPS) toTargetFrame(ch.getTargetNode(), target, path, output);
    if (path === 'translation' && inPlace) {
      // take away the steady travel (straight line from the first to the last key), keep the sway
      const n = output.length / 3, t0 = input[0], t1 = input[n - 1];
      const first = [output[0], output[2]], last = [output[(n - 1) * 3], output[(n - 1) * 3 + 2]];
      for (let k = 0; k < n; k++) {
        const f = (input[k] - t0) / (t1 - t0 || 1);
        output[k * 3] -= first[0] + (last[0] - first[0]) * f;
        output[k * 3 + 2] -= first[1] + (last[1] - first[1]) * f;
      }
    }
    const sampler = doc
      .createAnimationSampler()
      .setInterpolation(s.getInterpolation())
      .setInput(doc.createAccessor().setType('SCALAR').setArray(input).setBuffer(buffer))
      .setOutput(doc.createAccessor().setType(s.getOutput().getType()).setArray(output).setBuffer(buffer));
    anim.addSampler(sampler).addChannel(doc.createAnimationChannel().setTargetNode(target).setTargetPath(path).setSampler(sampler));
  }
  return anim;
}

const quatMul = (a, b) => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
  a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
  a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
];
/** Quaternion of turns about the bone's own X, Y, Z axes in degrees, applied in that order. */
function turnQuat([x, y, z]) {
  const axis = (deg, i) => {
    const h = (deg * Math.PI) / 360, q = [0, 0, 0, Math.cos(h)];
    q[i] = Math.sin(h);
    return q;
  };
  return quatMul(quatMul(axis(x, 0), axis(y, 1)), axis(z, 2));
}

/**
 * A clip made from clips already on `doc` (animation.json, source "derived"): every bone
 * moves as in clip `base`; the bones listed in `hold` freeze in the first pose of clip
 * `hold_from`; `turn` then turns single bones about their own axes (degrees). Needs no
 * library action, so a standing pose with a parcel or a letter costs nothing.
 */
export function deriveClip(doc, clip) {
  const find = (name) => {
    const a = doc.getRoot().listAnimations().find((a) => a.getName() === name);
    if (!a) throw new Error(`clip ${clip.name}: clip ${name} must come before it in animation.json`);
    return a;
  };
  const base = find(clip.base);
  const held = new Map();
  if (clip.hold_from) {
    for (const ch of find(clip.hold_from).listChannels()) {
      if (ch.getTargetPath() !== 'rotation') continue;
      const bone = ch.getTargetNode().getName().replace('mixamorig:', '');
      if ((clip.hold ?? []).includes(bone)) held.set(ch.getTargetNode(), Array.from(ch.getSampler().getOutput().getArray().slice(0, 4)));
    }
  }
  const turns = new Map(Object.entries(clip.turn ?? {}).map(([bone, deg]) => [`mixamorig:${bone}`, turnQuat(deg)]));
  const buffer = doc.getRoot().listBuffers()[0];
  const anim = doc.createAnimation(clip.name);
  const end = clipLength(base);
  for (const ch of base.listChannels()) {
    const target = ch.getTargetNode(), path = ch.getTargetPath(), s = ch.getSampler();
    let input = s.getInput().getArray().slice(), output = s.getOutput().getArray().slice();
    if (path === 'rotation' && held.has(target)) {
      input = new Float32Array([0, end]);
      output = new Float32Array([...held.get(target), ...held.get(target)]);
    }
    const turn = path === 'rotation' ? turns.get(target.getName()) : null;
    if (turn) for (let k = 0; k < output.length; k += 4) output.set(quatMul(Array.from(output.slice(k, k + 4)), turn), k);
    const sampler = doc
      .createAnimationSampler()
      .setInterpolation(s.getInterpolation())
      .setInput(doc.createAccessor().setType('SCALAR').setArray(input).setBuffer(buffer))
      .setOutput(doc.createAccessor().setType(s.getOutput().getType()).setArray(output).setBuffer(buffer));
    anim.addSampler(sampler).addChannel(doc.createAnimationChannel().setTargetNode(target).setTargetPath(path).setSampler(sampler));
  }
  return anim;
}

/** The shared clip file: reference skeleton without mesh, every planned clip. */
async function buildClipFile(plan, clips) {
  const doc = await io().read(join(RAW_DIR, plan.reference, 'rig', 'rigged.glb'));
  const root = doc.getRoot();
  for (const a of root.listAnimations()) a.dispose();
  const table = [];
  for (const clip of plan.clips) {
    if (clip.source === 'derived') {
      const made = deriveClip(doc, clip);
      table.push({ name: clip.name, length_s: +clipLength(made).toFixed(4), loop: clip.loop, pose_frames: clip.pose_frames ?? 1 });
      continue;
    }
    const src = clips.get(keyOf(clip));
    if (!src) throw new Error(`clip ${clip.name} (${keyOf(clip)}) missing in the reference files`);
    const entry = { name: clip.name, length_s: +clipLength(src.anim).toFixed(4), loop: clip.loop, pose_frames: clip.pose_frames ?? 1 };
    if (clip.in_place) entry.speed_m_s = +walkingSpeed(src.doc, src.anim).toFixed(4);
    table.push(entry);
    transferClip(doc, src.anim, clip.name, { inPlace: !!clip.in_place });
  }
  // the skeleton only: the clips need no mesh
  for (const n of root.listNodes()) if (n.getMesh()) n.setMesh(null).setSkin(null);
  for (const s of root.listSkins()) s.dispose();
  await doc.transform(resample({ tolerance: plan.resample_tolerance }), dedup(), prune({ keepLeaves: true }));
  const path = join(ANIM_DIR, 'clips.glb');
  await io().write(path, doc);
  return { path, table, hips: hipsOf(doc).getTranslation()[1] };
}

/** Rotation part of a column-major 4x4 matrix as a quaternion (no scale assumed). */
function matToQuat(m) {
  const [a, b, c, d, e, f, g, h, i] = [m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]];
  const tr = a + e + i;
  let q;
  if (tr > 0) { const s = Math.sqrt(tr + 1) * 2; q = [(h - f) / s, (c - g) / s, (d - b) / s, s / 4]; }
  else if (a > e && a > i) { const s = Math.sqrt(1 + a - e - i) * 2; q = [s / 4, (b + d) / s, (c + g) / s, (h - f) / s]; }
  else if (e > i) { const s = Math.sqrt(1 + e - a - i) * 2; q = [(b + d) / s, s / 4, (f + h) / s, (c - g) / s]; }
  else { const s = Math.sqrt(1 + i - a - e) * 2; q = [(c + g) / s, (f + h) / s, s / 4, (d - b) / s]; }
  const n = Math.hypot(...q);
  return q.map((x) => x / n);
}

/** Column-major matrix of a rigid transform. */
function rigid(q, t) {
  const [x, y, z, w] = q;
  return [
    1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0,
    2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0,
    2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0,
    t[0], t[1], t[2], 1,
  ];
}

/** Quaternion of the shortest turn that takes direction a to direction b. */
function shortestArc(a, b) {
  const la = Math.hypot(...a), lb = Math.hypot(...b);
  if (la < 1e-9 || lb < 1e-9) return [0, 0, 0, 1];
  const u = a.map((x) => x / la), v = b.map((x) => x / lb);
  const d = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
  if (d < -0.999999) return [0, 0, 0, 1];
  const q = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0], 1 + d];
  const n = Math.hypot(...q);
  return q.map((x) => x / n);
}

const rigidInverse = (q, t) => {
  const qi = qinv(q);
  const ti = qrot(qi, t).map((v) => -v);
  return rigid(qi, ti);
};

/**
 * Gives every bone of a figure the rest orientation of the reference skeleton, keeping
 * where its joints are. Meshy orients bones a little differently per figure; the shared
 * clips hold absolute bone rotations, so without this a figure whose hips lean in its
 * rest pose would be stretched. The bind pose (and so the mesh) does not change: the
 * inverse bind matrices follow the new bone frames.
 *
 * `follow` is for figures bound in another pose than the reference (Tripo rigs stand
 * with hanging arms, the reference in an A-pose): each bone frame is the reference
 * frame turned by the shortest arc from the reference bone's direction to the figure's,
 * so a clip that lets the arms hang leaves the mesh as it was bound.
 */
export function normalizeRest(doc, reference, { follow = false } = {}) {
  const refNodes = new Map(reference.getRoot().listNodes().map((n) => [n.getName(), n]));
  const refRot = new Map([...refNodes].map(([name, n]) => [name, matToQuat(n.getWorldMatrix())]));
  const skin = doc.getRoot().listSkins()[0];
  const joints = skin.listJoints();
  const byName = new Map(joints.map((j) => [j.getName(), j]));
  const arcs = new Map();
  const arcOf = (j) => {
    if (!follow) return [0, 0, 0, 1];
    if (arcs.has(j)) return arcs.get(j);
    const ref = refNodes.get(j.getName());
    // the bone points at the child both skeletons have
    const child = ref?.listChildren().find((c) => byName.get(c.getName())?.getParentNode() === j);
    let arc;
    if (child) {
      const dir = (a, b) => { const p = a.getWorldTranslation(), q = b.getWorldTranslation(); return [q[0] - p[0], q[1] - p[1], q[2] - p[2]]; };
      arc = shortestArc(dir(ref, child), dir(j, byName.get(child.getName())));
    } else {
      const parent = j.getParentNode();
      arc = parent && byName.has(parent.getName()) ? arcOf(parent) : [0, 0, 0, 1];
    }
    arcs.set(j, arc);
    return arc;
  };
  const world = new Map(joints.map((j) => {
    const ref = refRot.get(j.getName());
    return [j, { q: ref ? qmul(arcOf(j), ref) : matToQuat(j.getWorldMatrix()), p: j.getWorldTranslation() }];
  }));
  // the armature is still unscaled here, so world = armature space
  for (const j of joints) {
    const { q, p } = world.get(j);
    const parent = j.getParentNode();
    const pw = world.get(parent) ?? { q: matToQuat(parent?.getWorldMatrix() ?? rigid([0, 0, 0, 1], [0, 0, 0])), p: parent?.getWorldTranslation() ?? [0, 0, 0] };
    const pqi = qinv(pw.q);
    j.setRotation(qmul(pqi, q)).setTranslation(qrot(pqi, [p[0] - pw.p[0], p[1] - pw.p[1], p[2] - pw.p[2]]));
  }
  const ibm = skin.getInverseBindMatrices();
  joints.forEach((j, i) => {
    const { q, p } = world.get(j);
    ibm.setElement(i, rigidInverse(q, p));
  });
}

/**
 * Puts the rigged figure in place of its game file, keeping the unrigged one in raw.
 * Meshy rigs at one height; the armature is scaled back to the figure's own height.
 * Returns how far the game lifts the figure so its feet stay on the ground with the
 * shared clips: they hold the hips at the reference figure's height, so a figure with
 * shorter legs would sink. Measured in the first pose of the standing clip.
 */
async function installFigure(id, standing, reference) {
  const model = loadModel(id);
  const style = loadStyle();
  const rigged = join(RAW_DIR, id, 'rig', 'rigged.glb');
  if (!existsSync(rigged)) throw new Error(`${id}: not rigged yet (pp-assets rig ${id})`);
  const out = outputPath(model);
  const unrigged = processedPath(model);
  if (!existsSync(unrigged) && existsSync(out)) copyFileSync(out, unrigged);
  const doc = await io().read(rigged);
  for (const a of doc.getRoot().listAnimations()) a.dispose();
  normalizeRest(doc, reference, { follow: model.rig_source === 'tripo' });
  for (const m of doc.getRoot().listMaterials()) m.setRoughnessFactor(style.post.roughness).setMetallicFactor(style.post.metallic);
  const { tris } = await collectTriangles(doc);
  const height = bbox(trisPoints(tris)).size[1];
  const scale = model.size_m[1] ? model.size_m[1] / height : 1;
  const armature = doc.getRoot().listScenes()[0].listChildren().find((n) => n.getName() === ARMATURE);
  if (!armature) throw new Error(`${id}: no ${ARMATURE} node in the rig`);
  armature.setScale([scale, scale, scale]);
  await doc.transform(prune({ keepLeaves: true }));
  await io().write(out, doc);
  const posed = await io().read(out);
  poseFigure(posed, standing, 0);
  return -bbox(trisPoints((await skinnedTriangles(posed)).tris)).min[1];
}

export async function buildClips(ids) {
  const plan = loadAnimationPlan();
  mkdirSync(ANIM_DIR, { recursive: true });
  const { path, table, hips } = await buildClipFile(plan, await referenceClips(plan));
  const standing = (await io().read(path)).getRoot().listAnimations().find((a) => a.getName() === plan.standing_clip);
  if (!standing) throw new Error(`standing clip ${plan.standing_clip} missing`);
  const figures = {};
  const reference = await io().read(join(RAW_DIR, plan.reference, 'rig', 'rigged.glb'));
  for (const id of ids) figures[id] = +(await installFigure(id, standing, reference)).toFixed(4);
  const doc = {
    _doc: 'Generated by tools/asset-pipeline (pp-assets clips). speed_m_s: walking speed the clip shows; lift_m: how far the game lifts each figure so its feet stay on the ground (the clips hold the hips at reference_hips_m). pose_frames and lod: copied from assets/pipeline/animation.json.',
    crossfade_s: plan.crossfade_s,
    reference_hips_m: +hips.toFixed(4),
    lod: Object.fromEntries(Object.entries(plan.lod).filter(([k]) => k !== '_doc')),
    clips: table,
    lift_m: figures,
  };
  const tablePath = join(ANIM_DIR, 'clips.json');
  writeFileSync(tablePath, JSON.stringify(doc, null, 2) + '\n');
  return [path, tablePath, ...ids.map((id) => outputPath(loadModel(id)))];
}
