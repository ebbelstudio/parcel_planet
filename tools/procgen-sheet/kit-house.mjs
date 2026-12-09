// Builds kit houses from the delivered modules, following a plan written by
// `pp-procgen kit-plans <dir>`:
//   node tools/procgen-sheet/kit-house.mjs <row.plan.json> <out.glb> [modules dir]
// Every module is placed at its pivot and yaw; its materials role_<name> take
// the colour the plan gives that role for the house. The code-built parts
// (roof, side walls, blank cells) come from the glb next to the plan.
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { io } from '../asset-pipeline/src/mesh.mjs';

// gltf-transform lives in the asset pipeline's node_modules (npm ci there first)
const { mergeDocuments } = await import(new URL('../asset-pipeline/node_modules/@gltf-transform/functions/dist/index.js', import.meta.url).href);

const [planPath, out, modulesArg] = process.argv.slice(2);
if (!planPath || !out) {
  console.error('usage: node tools/procgen-sheet/kit-house.mjs <row.plan.json> <out.glb> [modules dir]');
  process.exit(2);
}
const repo = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const modulesDir = modulesArg ?? join(repo, 'assets/models/kit');
const plan = JSON.parse(readFileSync(planPath, 'utf8'));

const doc = await io().read(join(dirname(planPath), plan.code));
const scene = doc.getRoot().getDefaultScene() ?? doc.getRoot().listScenes()[0];

// one copy of each module mesh inside the target document
const modules = new Map();
async function moduleMesh(id) {
  if (!modules.has(id)) {
    const before = new Set(doc.getRoot().listMeshes());
    const beforeScenes = new Set(doc.getRoot().listScenes());
    mergeDocuments(doc, await io().read(join(modulesDir, `${id}.glb`)));
    for (const s of doc.getRoot().listScenes()) if (!beforeScenes.has(s)) s.dispose();
    modules.set(id, doc.getRoot().listMeshes().find((m) => !before.has(m)));
  }
  return modules.get(id);
}

let placed = 0, triangles = 0;
for (const house of plan.houses) {
  const tinted = new Map(); // module material -> material in this house's colours
  const tint = (mat) => {
    if (!tinted.has(mat)) {
      const role = mat.getName().replace(/^role_/, '');
      const c = house.tint[role];
      tinted.set(mat, c ? mat.clone().setName(`${mat.getName()}_${house.key}`).setBaseColorFactor([c[0], c[1], c[2], 1]) : mat);
    }
    return tinted.get(mat);
  };
  const meshes = new Map();
  for (const p of house.placements) {
    const src = await moduleMesh(p.module);
    if (!meshes.has(p.module)) {
      const mesh = doc.createMesh(`${p.module}_${house.key}`);
      for (const prim of src.listPrimitives()) mesh.addPrimitive(prim.clone().setMaterial(tint(prim.getMaterial())));
      meshes.set(p.module, mesh);
    }
    const half = p.yaw / 2;
    const node = doc.createNode(p.module)
      .setMesh(meshes.get(p.module))
      .setTranslation([p.at[0] + house.offset[0], p.at[1] + house.offset[1], p.at[2] + house.offset[2]])
      .setRotation([0, Math.sin(half), 0, Math.cos(half)])
      // stretch of the grid row (east-west cell width), in the module's own frame
      .setScale(p.scale ?? [1, 1, 1]);
    scene.addChild(node);
    placed += 1;
    for (const prim of src.listPrimitives()) triangles += (prim.getIndices()?.getCount() ?? prim.getAttribute('POSITION').getCount()) / 3;
  }
}
// the untinted originals are not drawn
for (const n of doc.getRoot().listNodes()) if ([...modules.values()].includes(n.getMesh())) n.dispose();
// a glb holds one buffer
const [buffer, ...rest] = doc.getRoot().listBuffers();
for (const acc of doc.getRoot().listAccessors()) acc.setBuffer(buffer);
for (const b of rest) b.dispose();
await io().write(out, doc);
console.log(`${plan.id}: ${plan.houses.length} houses, ${placed} modules, ${triangles} module triangles -> ${out}`);
