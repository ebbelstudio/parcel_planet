import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { buildPrompt, listModelIds, loadModel, loadStyle } from '../src/config.mjs';
import { Palette, hexToRgb } from '../src/palette.mjs';
import { connectedComponents, bbox, trisPoints } from '../src/mesh.mjs';
import { cutWheels, findWheels, fitScale, outputPath } from '../src/process.mjs';
import { NAME_RE, checkModel } from '../src/check.mjs';

test('every palette colour maps onto itself', () => {
  const p = Palette.load();
  assert.equal(p.colors.length, 34);
  p.colors.forEach((c, i) => assert.equal(p.nearest(...c.rgb), i, c.id));
});

test('snapping leaves only exact palette pixels', () => {
  const p = Palette.load();
  const px = Buffer.from([10, 200, 30, 255, 250, 250, 250, 255, 120, 60, 200, 0, 0, 0, 0, 255]);
  p.snapPixels(px, 4);
  assert.equal(p.exactShare(px, 4), 1);
  assert.equal(px[11], 255, 'alpha becomes opaque');
});

test('no pure black or white in the palette', () => {
  for (const c of Palette.load().colors) {
    assert.notDeepEqual(hexToRgb(c.hex), [0, 0, 0]);
    assert.notDeepEqual(hexToRgb(c.hex), [255, 255, 255]);
  }
});

test('fitScale: uniform axis fit and box fit', () => {
  assert.deepEqual(fitScale([1, 2, 1], [null, 1.7, null], 'y'), [0.85, 0.85, 0.85]);
  const s = fitScale([2, 1, 4], [1, null, 2], 'box');
  assert.deepEqual([s[0], s[2]], [0.5, 0.5]);
  assert.ok(Math.abs(s[1] - 0.5) < 1e-12, 'free axis takes the mean scale');
  assert.throws(() => fitScale([1, 1, 1], [null, null, null], 'box'));
  assert.deepEqual(fitScale([4, 2, 8], [16, null, 16], 'within'), [2, 2, 2], 'within: uniform, longest side fills');
});

test('naming rule', () => {
  assert.ok(NAME_RE.test('veh_postvan_a_v01.glb'));
  assert.ok(!NAME_RE.test('veh_PostVan_a_v01.glb'));
  assert.ok(!NAME_RE.test('car_postvan_a_v01.glb'));
  assert.ok(!NAME_RE.test('veh_postvan_a.glb'));
});

const cube = (cx, cy, cz, r) => {
  const v = (x, y, z) => [cx + x * r, cy + y * r, cz + z * r];
  // two triangles per face are enough for connectivity; use 4 faces sharing corners
  return [
    { p: [v(-1, -1, -1), v(1, -1, -1), v(1, 1, -1)] },
    { p: [v(-1, -1, -1), v(1, 1, -1), v(-1, 1, -1)] },
    { p: [v(-1, -1, 1), v(1, -1, 1), v(1, 1, 1)] },
    { p: [v(-1, -1, -1), v(-1, -1, 1), v(1, 1, 1)] },
  ];
};

test('wheels are found at the four bottom corners, front is +Z, left is +X', () => {
  const body = cube(0, 1.2, 0, 1);
  const wheels = [cube(0.8, 0.3, 1.5, 0.3), cube(-0.8, 0.3, 1.5, 0.3), cube(0.8, 0.3, -1.5, 0.3), cube(-0.8, 0.3, -1.5, 0.3)];
  const tris = [...body, ...wheels.flat()];
  const comps = connectedComponents(tris);
  assert.equal(comps.length, 5);
  const found = findWheels(comps, bbox(trisPoints(tris)));
  assert.deepEqual(Object.keys(found).sort(), ['wheel_fl', 'wheel_fr', 'wheel_rl', 'wheel_rr']);
  assert.ok(found.wheel_fl.b.center[0] > 0 && found.wheel_fl.b.center[2] > 0);
  assert.ok(found.wheel_rr.b.center[0] < 0 && found.wheel_rr.b.center[2] < 0);
});

test('model templates are complete and prompts keep the fixed style part', () => {
  const style = loadStyle();
  for (const id of listModelIds()) {
    const m = loadModel(id);
    assert.ok(m.object && !/text|logo|letter/i.test(m.object), `${id}: object part`);
    assert.ok(buildPrompt(m, style).endsWith(style.style), `${id}: style part`);
    assert.equal(m.size_m.length, 3, `${id}: size_m`);
    assert.ok(m.target_polycount >= m.category.triangles[0] && m.target_polycount <= m.category.triangles[1], `${id}: polycount in budget`);
  }
  for (const a of style.style_anchors) assert.ok(listModelIds().includes(a), `anchor ${a} has a template`);
});

// Every model that is in the repo must pass the acceptance checks.
test('committed models pass the acceptance checks', async () => {
  const ids = listModelIds().filter((id) => existsSync(outputPath(loadModel(id))));
  for (const id of ids) {
    const r = await checkModel(id, { writeMeta: false });
    assert.ok(r.ok, `${id}: ${r.failures.join('; ')}`);
  }
});

test('decal sources use palette colours only and every decal is rendered', async () => {
  const { readFileSync, existsSync } = await import('node:fs');
  const { join } = await import('node:path');
  const { DECALS_DIR, listDecals, svgColors } = await import('../src/decals.mjs');
  const { Palette } = await import('../src/palette.mjs');
  const hexes = new Set(Palette.load().colors.map((c) => c.hex.toUpperCase()));
  const names = listDecals();
  assert.ok(names.includes('fragile') && names.includes('shipping_label'));
  for (const name of names) {
    for (const hex of svgColors(readFileSync(join(DECALS_DIR, 'src', `${name}.svg`), 'utf8')))
      assert.ok(hexes.has(hex), `${name}.svg uses ${hex}, not a palette colour`);
    assert.ok(existsSync(join(DECALS_DIR, `${name}.png`)), `${name}.png missing, run pp-assets decals`);
  }
});

test('palette_remap swaps one exact palette colour and leaves the others', async () => {
  const { remapColors } = await import('../src/process.mjs');
  const palette = Palette.load();
  const rgb = (id) => palette.colors[palette.byId.get(id)].rgb;
  const data = Buffer.from([...rgb('roof_slate'), ...rgb('mint')]);
  remapColors(data, 3, palette, { roof_slate: 'plaster_cream' });
  assert.deepEqual([...data], [...rgb('plaster_cream'), ...rgb('mint')]);
  assert.throws(() => remapColors(data, 3, palette, { nope: 'mint' }), /unknown colour/);
});

test('terrain textures tile without seams and use palette colours only', async () => {
  const { terrainPixels, loadTerrain, TERRAIN_DIR } = await import('../src/terrain.mjs');
  const { join } = await import('node:path');
  const palette = Palette.load();
  const cfg = loadTerrain();
  for (const type of Object.keys(cfg.types)) {
    const { data, size } = terrainPixels(type, cfg, palette);
    for (let p = 0; p < data.length; p += 3) assert.ok(palette.isExact(data[p], data[p + 1], data[p + 2]), `${type}: off-palette pixel`);
    // seam check: neighbouring pixels across the wrap differ no more often than inside the tile
    const px = (x, y) => data.readUIntBE(((y % size) * size + (x % size)) * 3, 3);
    let across = 0, inside = 0;
    for (let y = 0; y < size; y++) {
      across += px(size - 1, y) !== px(0, y);
      inside += px(size / 2 - 1, y) !== px(size / 2, y);
    }
    assert.ok(across <= inside + size * 0.1, `${type}: visible seam (${across} vs ${inside})`);
    assert.ok(existsSync(join(TERRAIN_DIR, `${type}.png`)), `${type}.png missing, run pp-assets terrain`);
  }
});

test('every nature model names known biomes', () => {
  const known = new Set(['temperate', 'boreal', 'arid', 'tropical', 'alpine']);
  for (const id of listModelIds().filter((i) => i.startsWith('nat_'))) {
    const m = loadModel(id);
    assert.ok(Array.isArray(m.biomes) && m.biomes.length, `${id}: biomes missing`);
    for (const b of m.biomes) assert.ok(known.has(b), `${id}: unknown biome ${b}`);
  }
});

test('procedural flowers: palette colours, tintable petal material, deterministic build', async () => {
  const { buildProcedural } = await import('../src/procedural.mjs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { readFileSync } = await import('node:fs');
  const palette = Palette.load();
  const ids = listModelIds().filter((id) => loadModel(id).procedural);
  assert.ok(ids.length >= 4, 'procedural flower models exist');
  for (const id of ids) {
    const g = loadModel(id).procedural;
    const c = g.container ?? {};
    for (const col of [g.stem_color, g.center_color, ...g.petal_colors, c.color, c.soil].filter(Boolean))
      assert.ok(palette.byId.has(col), `${id}: ${col} is not a palette colour`);
    assert.ok(g.petal_colors.length >= 2, `${id}: petal needs several colours to tint`);
  }
  // same template, same seed -> byte-identical model
  const model = loadModel(ids[0]);
  const a = join(tmpdir(), 'pp_proc_a.glb'), b = join(tmpdir(), 'pp_proc_b.glb');
  const tri = await buildProcedural(model, a);
  await buildProcedural(model, b);
  assert.ok(readFileSync(a).equals(readFileSync(b)), 'procedural build is deterministic');
  assert.ok(tri.triangles > 0);
});

test('rigged figures stand on the ground with the shared clips and keep their height', async () => {
  const { readFileSync } = await import('node:fs');
  const { join } = await import('node:path');
  const { ANIM_DIR } = await import('../src/clips.mjs');
  const { poseFigure } = await import('../src/animsheet.mjs');
  const { skinnedTriangles } = await import('../src/skin.mjs');
  const { io: gio, bbox: box, trisPoints: pts } = await import('../src/mesh.mjs');
  const { loadModel: load } = await import('../src/config.mjs');
  const { outputPath: outPath } = await import('../src/process.mjs');
  const table = JSON.parse(readFileSync(join(ANIM_DIR, 'clips.json'), 'utf8'));
  const clips = (await gio().read(join(ANIM_DIR, 'clips.glb'))).getRoot().listAnimations();
  const standing = ['idle', 'walk', 'wait', 'talk'];
  for (const [id, lift] of Object.entries(table.lift_m)) {
    const model = load(id);
    for (const name of standing) {
      const doc = await gio().read(outPath(model));
      const clip = clips.find((c) => c.getName() === name);
      poseFigure(doc, clip, 0);
      const b = box(pts((await skinnedTriangles(doc)).tris));
      const feet = b.min[1] + lift;
      assert.ok(Math.abs(feet) < 0.06, `${id} ${name}: feet at ${feet.toFixed(3)} m`);
      if (name === 'idle') assert.ok(Math.abs(b.size[1] - model.size_m[1]) / model.size_m[1] < 0.08, `${id}: height ${b.size[1].toFixed(2)} m, wants ${model.size_m[1]}`);
    }
  }
});

test('tripo requests: style part kept, most specific negative prompt, kit face limit', async () => {
  const { loadTripo, negativePrompt, tripoRequest } = await import('../src/tripo.mjs');
  const tripo = loadTripo();
  const style = loadStyle();
  assert.equal(tripo.request.family, 'hd');
  for (const id of Object.keys(tripo.prompts)) {
    assert.ok(listModelIds().includes(id), `tripo.json prompts: unknown model ${id}`);
    assert.match(tripo.prompts[id], /no text/, `${id}: override prompt drops the no-text rule`);
  }
  for (const key of Object.keys(tripo.negative)) {
    assert.ok(key === 'default' || /^bld_kit_(wall|overlay|roof)$/.test(key) || listModelIds().includes(key), `negative: unknown key ${key}`);
  }
  for (const id of listModelIds()) {
    const req = tripoRequest(id, { tripo, style });
    const model = loadModel(id);
    if (!tripo.prompts[id]) assert.ok(req.prompt_text.endsWith(style.style), `${id}: style part missing`);
    assert.ok(req.prompt_text.length <= 2000, `${id}: Tripo takes at most 2000 characters`);
    if (model.kit) assert.ok(req.face_limit >= model.triangles[1], `${id}: face limit below the kit budget`);
  }
  const wall = loadModel('bld_kit_window_plain');
  assert.equal(negativePrompt(wall, tripo), tripo.negative.bld_kit_wall);
  assert.equal(negativePrompt(loadModel('bld_kit_cornice'), tripo), tripo.negative.bld_kit_cornice);
  assert.equal(negativePrompt({ id: 'veh_x' }, tripo), tripo.negative.default);
});

test('every fitted kit module belongs to a kit template and comes with its Blender file', async () => {
  const { readdirSync } = await import('node:fs');
  const dir = new URL('../../../assets/models/kit/', import.meta.url);
  if (!existsSync(dir)) return;
  const files = readdirSync(dir);
  for (const f of files.filter((f) => f.endsWith('.glb'))) {
    const id = f.slice(0, -4);
    assert.ok(loadModel(id).kit, `${f}: no kit template`);
    assert.ok(files.includes(`${id}.blend`), `${f}: Blender file missing`);
  }
});

test('fitted kit modules span whole 2 m grid cells from east to west', async () => {
  // Bauraster (docs/konzepte/bauraster-umstellung.md): modules fill whole cells; only
  // roof pieces (dormers) stay narrower than their cell.
  const { readdirSync, readFileSync } = await import('node:fs');
  const { NodeIO, getBounds } = await import('@gltf-transform/core');
  const { fileURLToPath } = await import('node:url');
  const { KHRONOS_EXTENSIONS } = await import('@gltf-transform/extensions');
  const kit = JSON.parse(readFileSync(new URL('../../../assets/pipeline/kit.json', import.meta.url)));
  const dir = new URL('../../../assets/models/kit/', import.meta.url);
  if (!existsSync(dir)) return;
  const io = new NodeIO().registerExtensions(KHRONOS_EXTENSIONS);
  for (const f of readdirSync(dir).filter((f) => f.endsWith('.glb'))) {
    const model = loadModel(f.slice(0, -4));
    if (model.kit.kind === 'roof') continue;
    const doc = await io.read(fileURLToPath(new URL(f, dir)));
    const { min, max } = getBounds(doc.getRoot().listScenes()[0]);
    const width = kit.grid_m * model.kit.cells;
    assert.ok(Math.abs(min[0] + width / 2) < 0.005 && Math.abs(max[0] - width / 2) < 0.005, `${f}: x from ${min[0]} to ${max[0]}, cell is ${width} m`);
  }
});

test('dilation fills the background between UV islands with island colours', async () => {
  const { coverage, dilate, trimRims } = await import('../src/dilate.mjs');
  const size = 8;
  // one triangle over the left half
  const mask = coverage([0, 0, 0.45, 0, 0, 0.99], size);
  assert.ok(mask[0] === 1 && mask[size * size - 1] === 0);
  const rgba = Buffer.alloc(size * size * 4);
  for (let i = 0; i < size * size; i++) rgba.set(mask[i] ? [200, 80, 60, 255] : [40, 90, 60, 255], i * 4);
  const out = dilate(rgba, trimRims(rgba, mask, size), size);
  for (let i = 0; i < size * size; i++) assert.deepEqual([...out.subarray(i * 4, i * 4 + 3)], [200, 80, 60], `texel ${i}`);
});

test('welded wheels: dark low faces at the corners become wheels, the body stays', () => {
  // body 2 x 1.5 x 4 m, one dark quad low at each corner, one dark window high up
  const quad = (x, y, z, dark) => [
    { p: [[x, y, z], [x, y + 0.2, z], [x, y, z + 0.2]], dark },
    { p: [[x, y + 0.2, z], [x, y + 0.2, z + 0.2], [x, y, z + 0.2]], dark },
  ];
  const faces = [
    ...[-0.95, 0.95].flatMap((x) => [-1.5, 1.3].flatMap((z) => [...quad(x, 0, z, true), ...quad(x, 0.2, z, true)])),
    ...quad(0.95, 1.2, 0, true),
    ...quad(0.95, 0.7, 0, false),
  ];
  const box = { min: [-1, 0, -2], center: [0, 0.75, 0], size: [2, 1.5, 4] };
  const wheels = cutWheels(faces, box);
  assert.deepEqual(Object.keys(wheels).sort(), ['wheel_fl', 'wheel_fr', 'wheel_rl', 'wheel_rr']);
  for (const w of Object.values(wheels)) assert.equal(w.tris.length, 4);
  assert.ok(wheels.wheel_fl.b.center[0] > 0 && wheels.wheel_fl.b.center[2] > 0, 'front left is +X, +Z');
  // a wheel that was already found as a part of its own is not cut again
  assert.deepEqual(Object.keys(cutWheels(faces, box, { wheel_fl: {} })).sort(), ['wheel_fr', 'wheel_rl', 'wheel_rr']);
});

test('figures with firm colours carry a material per slot that the game can tint', async () => {
  const { io: gio } = await import('../src/mesh.mjs');
  const { loadModel: load, listModelIds: list } = await import('../src/config.mjs');
  const { outputPath: outPath } = await import('../src/process.mjs');
  const ids = list().filter((id) => id.startsWith('chr_pop_'));
  let staff = 0;
  for (const id of ids) {
    const model = load(id);
    const slots = Object.keys(model.firm_colors ?? {});
    if (!slots.length) continue;
    staff += 1;
    const doc = await gio().read(outPath(model));
    for (const slot of slots) {
      const material = doc.getRoot().listMaterials().find((m) => m.getName() === slot);
      assert.ok(material, `${id}: material ${slot} missing`);
      assert.equal(material.getBaseColorTexture(), null, `${id}: ${slot} must be untextured`);
      const used = doc.getRoot().listMeshes().flatMap((m) => m.listPrimitives()).filter((p) => p.getMaterial() === material);
      assert.ok(used.some((p) => p.getIndices().getCount() >= 300), `${id}: ${slot} covers too few faces`);
    }
  }
  assert.ok(staff >= 3, 'staff figures with firm colours');
});

test('derived clips stand like their base clip and move only the arms they hold', async () => {
  const { join } = await import('node:path');
  const { ANIM_DIR } = await import('../src/clips.mjs');
  const { loadAnimationPlan } = await import('../src/rig.mjs');
  const { io: gio } = await import('../src/mesh.mjs');
  const plan = loadAnimationPlan();
  const anims = (await gio().read(join(ANIM_DIR, 'clips.glb'))).getRoot().listAnimations();
  const first = (anim) => new Map(anim.listChannels().filter((c) => c.getTargetPath() === 'rotation').map((c) => [c.getTargetNode().getName().replace('mixamorig:', ''), Array.from(c.getSampler().getOutput().getArray().slice(0, 4))]));
  const derived = plan.clips.filter((c) => c.source === 'derived');
  assert.deepEqual(derived.map((c) => c.name), ['hold_box', 'hold_letter']);
  for (const clip of derived) {
    const made = first(anims.find((a) => a.getName() === clip.name)), base = first(anims.find((a) => a.getName() === clip.base));
    const held = first(anims.find((a) => a.getName() === clip.hold_from));
    for (const [bone, q] of base) {
      // a held bone keeps the first pose of hold_from, every other bone that of the base clip
      const want = clip.hold.includes(bone) ? held.get(bone) : q;
      const same = made.get(bone).every((v, i) => Math.abs(v - want[i]) < 1e-4);
      assert.equal(same, !(bone in clip.turn), `${clip.name}: ${bone}`);
    }
  }
});
