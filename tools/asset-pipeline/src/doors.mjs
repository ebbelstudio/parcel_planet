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

/**
 * The cargo hold behind the rear doors, built before they are cut: a room with floor,
 * walls, ceiling and shelves along both sides, open to the rear, in its own node `hold`.
 * `socket_hold` marks where a figure stands in the aisle. Shares are of the body's size.
 */
function addHold(doc, body, model, hold) {
  const root = doc.getRoot();
  const pts = body.getMesh().listPrimitives().flatMap((p) => { const a = p.getAttribute('POSITION'); return Array.from({ length: a.getCount() }, (_, i) => a.getElement(i, [])); });
  const min = [0, 1, 2].map((j) => Math.min(...pts.map((p) => p[j]))), max = [0, 1, 2].map((j) => Math.max(...pts.map((p) => p[j])));
  const size = max.map((m, j) => m - min[j]);
  const back = pts.filter((p) => p[2] < min[2] + 0.3 * size[2] && p[1] > min[1] + 0.4 * size[1]).map((p) => p[0]);
  const [bx0, bx1] = [Math.min(...back), Math.max(...back)];
  const cx = (bx0 + bx1) / 2;
  const hw = hold.half_width * (bx1 - bx0);
  const [y0, y1] = [min[1] + hold.bottom * size[1], min[1] + hold.top * size[1]];
  const [z0, z1] = [min[2] + hold.rear_inset * size[2], min[2] + hold.length * size[2]];
  const palette = Palette.load();
  const buffer = root.listBuffers()[0];
  const style = loadStyle().post;
  const groups = new Map();
  const quad = (color, a, b, c, d) => {
    const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], v = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
    const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    const l = Math.hypot(...n) || 1;
    const g = groups.get(color) ?? groups.set(color, { pos: [], nor: [] }).get(color);
    for (const p of [a, b, c, a, c, d]) {
      g.pos.push(...p);
      g.nor.push(n[0] / l, n[1] / l, n[2] / l);
    }
  };
  // a box seen from outside (shelves) or from inside (the room, without its rear wall)
  const box = (color, lo, hi, inside) => {
    const [x0, yl, zl] = lo, [x1, yh, zh] = hi;
    const faces = [
      [[x0, yl, zl], [x1, yl, zl], [x1, yl, zh], [x0, yl, zh]], // bottom, looks up from inside
      [[x0, yh, zh], [x1, yh, zh], [x1, yh, zl], [x0, yh, zl]], // top
      [[x0, yl, zl], [x0, yl, zh], [x0, yh, zh], [x0, yh, zl]], // -x
      [[x1, yl, zh], [x1, yl, zl], [x1, yh, zl], [x1, yh, zh]], // +x
      [[x1, yl, zh], [x1, yh, zh], [x0, yh, zh], [x0, yl, zh]], // +z, looks back from inside
    ];
    if (!inside) faces.push([[x0, yl, zl], [x0, yh, zl], [x1, yh, zl], [x1, yl, zl]]);
    faces.forEach((f, i) => quad(typeof color === 'function' ? color(i) : color, ...(inside ? f : [...f].reverse())));
  };
  box((i) => (i === 0 ? hold.floor : hold.wall), [cx - hw, y0, z0], [cx + hw, y1, z1], true);
  const depth = hold.shelf_depth * (bx1 - bx0);
  for (const s of [-1, 1]) {
    const [xa, xb] = s < 0 ? [cx - hw, cx - hw + depth] : [cx + hw - depth, cx + hw];
    for (const share of hold.shelves) {
      const y = y0 + share * (y1 - y0);
      box(hold.shelf, [xa, y - 0.02, z0 + 0.1], [xb, y + 0.02, z1 - 0.05], false);
    }
  }
  const mesh = doc.createMesh('hold');
  for (const [color, g] of groups) {
    const [r, gg, b] = palette.colors[palette.byId.get(color)].rgb;
    const name = `hold_${color}`;
    const material = root.listMaterials().find((m) => m.getName() === name)
      ?? doc.createMaterial(name).setBaseColorFactor([srgbToLinear(r), srgbToLinear(gg), srgbToLinear(b), 1]).setRoughnessFactor(style.roughness).setMetallicFactor(style.metallic);
    mesh.addPrimitive(doc.createPrimitive().setMaterial(material)
      .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(new Float32Array(g.pos)).setBuffer(buffer))
      .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(new Float32Array(g.nor)).setBuffer(buffer)));
  }
  const shift = body.getTranslation();
  model.addChild(doc.createNode('hold').setMesh(mesh).setTranslation(shift));
  model.addChild(doc.createNode('socket_hold').setTranslation([cx + shift[0], y0 + shift[1], (z0 + z1) / 2 + shift[2]]));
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
  const hold = (plan.holds ?? []).find((h) => id.startsWith(h.prefix));
  if (hold && !nodes.some((n) => n.getName() === 'hold')) addHold(doc, body, model, hold);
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
    if (rear) {
      // across the body the rear counts, not the mirrors up front
      const back = all.filter((p) => p[0] > max[0] - 0.3 * size[0] && p[1] > min[1] + 0.4 * size[1]).map((p) => p[2]);
      [min[2], max[2]] = [Math.min(...back), Math.max(...back)];
      size[2] = max[2] - min[2];
    }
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
      return cx >= box.x[0] && cx <= box.x[1] && (nx / len) * side > (door.facing ?? 0.3);
    };
    const inBand = (t) => { const cx = (t[0].POSITION[0] + t[1].POSITION[0] + t[2].POSITION[0]) / 3; return cx >= box.x[0] && cx <= box.x[1]; };
    const split = prims.map(({ prim: p, tris }) => {
      const keep = [], inDoor = [];
      for (const t of tris) {
        const facing = onSide(t);
        // in front of a hold nothing may stay in the opening: what does not face out is dropped
        if (!facing && !(rear && hold && inBand(t))) {
          keep.push(t);
          continue;
        }
        const [i, o] = clipTriangle(t, box);
        if (facing) inDoor.push(...i);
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
    if (!(rear && hold)) newBody.addPrimitive(doc.createPrimitive().setMaterial(interior)
      .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(new Float32Array(back.flat(2))).setBuffer(buffer))
      .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(new Float32Array(back.flatMap((t) => t.flatMap(() => turnBack([side, 0, 0]))))).setBuffer(buffer)));
    if (rear && hold) {
      // the inner lining of a cargo door, seen once it stands open
      const lining = root.listMaterials().find((m) => m.getName() === `hold_${hold.wall}`);
      const inner = split.flatMap((s) => s.door).map((t) => [t[0], t[2], t[1]].map((v) => turnBack([v.POSITION[0] - 0.02, v.POSITION[1], v.POSITION[2]]).map((x, k) => x - hinge[k])));
      doorMesh.addPrimitive(doc.createPrimitive().setMaterial(lining)
        .setAttribute('POSITION', doc.createAccessor().setType('VEC3').setArray(new Float32Array(inner.flat(2))).setBuffer(buffer))
        .setAttribute('NORMAL', doc.createAccessor().setType('VEC3').setArray(new Float32Array(inner.flatMap((t) => t.flatMap(() => turnBack([-1, 0, 0]))))).setBuffer(buffer)));
    }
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
