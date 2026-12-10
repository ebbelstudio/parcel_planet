// Doors of vehicle models (assets/pipeline/doors.json): the body triangles inside a door
// box become their own node, pivoted on the front edge (the hinge), and a dark panel
// closes the opening behind it. The game swings the node about its local Y axis.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { PIPELINE_DIR, loadStyle } from './config.mjs';
import { io } from './mesh.mjs';
import { Palette } from './palette.mjs';

export function loadDoorPlan() {
  return JSON.parse(readFileSync(join(PIPELINE_DIR, 'doors.json'), 'utf8'));
}

/** The door entries of the plan that apply to a model id. */
export function doorsFor(id, plan = loadDoorPlan()) {
  return plan.vehicles.filter((v) => id.startsWith(v.prefix)).flatMap((v) => v.doors);
}

const srgbToLinear = (c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);

function triangles(prim) {
  const attrs = prim.listSemantics().map((s) => [s, prim.getAttribute(s)]);
  const idx = prim.getIndices();
  const count = idx ? idx.getCount() : attrs[0][1].getCount();
  const at = (i) => (idx ? idx.getScalar(i) : i);
  const out = [];
  for (let i = 0; i + 2 < count; i += 3) {
    const vs = [at(i), at(i + 1), at(i + 2)].map((k) => Object.fromEntries(attrs.map(([s, a]) => [s, a.getElement(k, [])])));
    out.push(vs);
  }
  return out;
}

const lerpV = (a, b, t) => Object.fromEntries(Object.keys(a).map((s) => [s, a[s].map((x, j) => x + (b[s][j] - x) * t)]));

/** Splits a polygon by the plane `axis = value`: [part with axis >= value, part below]. */
function splitPoly(poly, axis, value) {
  const above = [], below = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i], b = poly[(i + 1) % poly.length];
    const da = a.POSITION[axis] - value, db = b.POSITION[axis] - value;
    if (da >= 0) above.push(a);
    else below.push(a);
    if ((da >= 0) !== (db >= 0)) {
      const m = lerpV(a, b, da / (da - db));
      above.push(m);
      below.push(m);
    }
  }
  return [above.length >= 3 ? above : null, below.length >= 3 ? below : null];
}

const fan = (poly) => poly.slice(1, -1).map((_, i) => [poly[0], poly[i + 1], poly[i + 2]]);

/** Clips a triangle to the box (z and y bounds): [triangles inside, triangles outside]. */
function clipTriangle(tri, box) {
  const inside = [], outside = [];
  let rest = tri;
  for (const [axis, lo, hi] of [[2, ...box.z], [1, ...box.y]]) {
    if (!rest) break;
    const [up, down] = splitPoly(rest, axis, lo);
    if (down) outside.push(...fan(down));
    rest = up;
    if (!rest) break;
    const [over, under] = splitPoly(rest, axis, hi);
    if (over) outside.push(...fan(over));
    rest = under;
  }
  if (rest) inside.push(...fan(rest));
  return [inside, outside];
}

function writePrim(doc, prim, tris, shift) {
  const sems = prim.listSemantics();
  const buffer = doc.getRoot().listBuffers()[0];
  const out = doc.createPrimitive().setMaterial(prim.getMaterial());
  for (const s of sems) {
    const src = prim.getAttribute(s);
    const n = src.getElementSize();
    const arr = new Float32Array(tris.length * 3 * n);
    tris.forEach((t, i) => t.forEach((v, k) => {
      const e = s === 'POSITION' ? v[s].map((x, j) => x - shift[j]) : v[s];
      arr.set(e, (i * 3 + k) * n);
    }));
    out.setAttribute(s, doc.createAccessor().setType(src.getType()).setArray(arr).setBuffer(buffer));
  }
  return out;
}

/** Cuts the planned doors out of the model at `path` (in place). Returns the door names cut. */
export async function cutDoors(id, path, plan = loadDoorPlan()) {
  const doors = doorsFor(id, plan);
  if (!doors.length) return [];
  const doc = await io().read(path);
  const root = doc.getRoot();
  const nodes = root.listNodes();
  const body = nodes.find((n) => n.getName() === 'body');
  if (!body?.getMesh()) throw new Error(`${id}: no body node to cut doors from`);
  const model = root.listScenes()[0].listChildren()[0];
  const cut = [];
  for (const door of doors) {
    if (nodes.some((n) => n.getName() === door.node)) {
      cut.push(door.node);
      continue;
    }
    const mesh = body.getMesh();
    // A rear door is cut like a side door in a frame turned a quarter about Y: there the
    // rear looks to +X and the door box runs along the body's width.
    const rear = door.face === 'rear';
    const side = rear ? 1 : door.side;
    const turn = rear ? (p) => [-p[2], p[1], p[0]] : (p) => p;
    const turnBack = rear ? (p) => [p[2], p[1], -p[0]] : (p) => p;
    const turned = (tris, f) => tris.map((t) => t.map((v) => ({ ...v, POSITION: f(v.POSITION), ...(v.NORMAL ? { NORMAL: f(v.NORMAL) } : {}) })));
    const prims = mesh.listPrimitives().map((p) => ({ prim: p, tris: turned(triangles(p), turn) }));
    const all = prims.flatMap((p) => p.tris.map((t) => t.map((v) => v.POSITION)).flat());
    const min = [0, 1, 2].map((j) => Math.min(...all.map((p) => p[j])));
    const max = [0, 1, 2].map((j) => Math.max(...all.map((p) => p[j])));
    const size = max.map((m, j) => m - min[j]);
    const cz = (min[2] + max[2]) / 2;
    const box = {
      z: [cz + door.back * size[2], cz + door.front * size[2]],
      y: [min[1] + door.bottom * size[1], min[1] + door.top * size[1]],
      x: side > 0 ? [max[0] - door.depth * size[0], Infinity] : [-Infinity, min[0] + door.depth * size[0]],
    };
    // side triangles facing out within the side band are clipped to the door box
    const onSide = (t) => {
      const [a, b, d] = t.map((v) => v.POSITION);
      const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], e2 = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
      const nx = e1[1] * e2[2] - e1[2] * e2[1];
      const len = Math.hypot(nx, e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]) || 1;
      const cx = (a[0] + b[0] + d[0]) / 3;
      return cx >= box.x[0] && cx <= box.x[1] && (nx / len) * side > 0.3;
    };
    const split = prims.map(({ prim: p, tris }) => {
      const keep = [], inDoor = [];
      for (const t of tris) {
        if (!onSide(t)) {
          keep.push(t);
          continue;
        }
        const [i, o] = clipTriangle(t, box);
        inDoor.push(...i);
        keep.push(...o);
      }
      return { prim: p, keep, door: inDoor };
    });
    const doorPts = split.flatMap((s) => s.door.flat().map((v) => v.POSITION));
    if (doorPts.length < 9) throw new Error(`${id}: ${door.node} box holds no side triangles`);
    const outer = side > 0 ? Math.max(...doorPts.map((p) => p[0])) : Math.min(...doorPts.map((p) => p[0]));
    const dy = [Math.min(...doorPts.map((p) => p[1])), Math.max(...doorPts.map((p) => p[1]))];
    const dz = [Math.min(...doorPts.map((p) => p[2])), Math.max(...doorPts.map((p) => p[2]))];
    const hinge = turnBack([outer, (dy[0] + dy[1]) / 2, door.hinge === 'back' ? dz[0] : dz[1]]);
    const bodyShift = body.getTranslation();
    const doorMesh = doc.createMesh(door.node);
    const newBody = doc.createMesh(mesh.getName());
    for (const s of split) {
      if (s.keep.length) newBody.addPrimitive(writePrim(doc, s.prim, turned(s.keep, turnBack), [0, 0, 0]));
      if (s.door.length) doorMesh.addPrimitive(writePrim(doc, s.prim, turned(s.door, turnBack), hinge));
    }
    // the opening behind the door: the door's shape again, a little inside and dark
    const palette = Palette.load();
    const [r, g, b] = palette.colors[palette.byId.get(plan.interior_color)].rgb;
    let interior = root.listMaterials().find((m) => m.getName() === 'interior');
    interior ??= doc.createMaterial('interior').setBaseColorFactor([srgbToLinear(r), srgbToLinear(g), srgbToLinear(b), 1]).setRoughnessFactor(loadStyle().post.roughness).setMetallicFactor(loadStyle().post.metallic);
    const inset = plan.inset_m * side;
    const back = split.flatMap((s) => s.door).map((t) => t.map((v) => turnBack([v.POSITION[0] - inset, v.POSITION[1], v.POSITION[2]])));
    const buffer = root.listBuffers()[0];
    newBody.addPrimitive(doc.createPrimitive().setMaterial(interior)
      .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(new Float32Array(back.flat(2))).setBuffer(buffer))
      .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(new Float32Array(back.flatMap((t) => t.flatMap(() => turnBack([side, 0, 0]))))).setBuffer(buffer)));
    mesh.dispose();
    body.setMesh(newBody);
    model.addChild(doc.createNode(door.node).setMesh(doorMesh).setTranslation(hinge.map((v, j) => v + bodyShift[j])));
    cut.push(door.node);
  }
  await io().write(path, doc);
  return cut;
}

/** Contact sheet of the doors: each model shut, open, and open from behind. */
export async function renderDoorSheet(ids, out) {
  const sharp = (await import('sharp')).default;
  const { collectTriangles } = await import('./mesh.mjs');
  const { renderTris } = await import('./sheet.mjs');
  const { loadModel } = await import('./config.mjs');
  const { outputPath } = await import('./process.mjs');
  const plan = loadDoorPlan();
  const tiles = [];
  for (const id of ids) {
    const doors = doorsFor(id, plan);
    for (const [open, yaw] of [[0, 60], [1, 60], [1, 140]]) {
      const doc = await io().read(outputPath(loadModel(id)));
      for (const d of doors) {
        const node = doc.getRoot().listNodes().find((n) => n.getName() === d.node);
        const a = (-d.side * d.open_deg * open * Math.PI) / 180;
        node?.setRotation([0, Math.sin(a / 2), 0, Math.cos(a / 2)]);
      }
      const { tris, textures } = await collectTriangles(doc);
      tiles.push(await renderTris(tris, textures, { yawDeg: yaw, pitchDeg: 20 }));
    }
  }
  const meta = await sharp(tiles[0]).metadata();
  const cols = 6, rows = Math.ceil(tiles.length / cols);
  const palette = Palette.load();
  await sharp({ create: { width: meta.width * cols, height: meta.height * rows, channels: 3, background: palette.colors[palette.byId.get('light')].hex } })
    .composite(tiles.map((t, i) => ({ input: t, left: (i % cols) * meta.width, top: Math.floor(i / cols) * meta.height })))
    .png()
    .toFile(out);
  return out;
}
