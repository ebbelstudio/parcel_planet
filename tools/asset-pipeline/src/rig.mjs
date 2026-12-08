// Meshy rigging and library animations (spec docs/specs/animation.md, "Figuren").
// rig:     sends the finished, palette-snapped character glb to Meshy rigging (one shared
//          skeleton template for every figure) and downloads the rigged glb and the two
//          basic clips into assets/raw/<id>/rig/ at once.
// animate: applies library actions to one rigged reference figure. The clips are later
//          carried over to every figure, because all share the same skeleton.
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { PIPELINE_DIR, loadModel } from './config.mjs';
import { appendTaskLog, rawDir, readTaskLog, run } from './generate.mjs';
import { download } from './meshy.mjs';
import { outputPath, processedPath } from './process.mjs';

export function loadAnimationPlan() {
  return JSON.parse(readFileSync(join(PIPELINE_DIR, 'animation.json'), 'utf8'));
}

export function rigDir(id) {
  const d = join(rawDir(id), 'rig');
  mkdirSync(d, { recursive: true });
  return d;
}

/** The last successful rigging task of a figure, from its task log. */
export function lastRig(id) {
  return readTaskLog(id).steps.filter((s) => s.stage === 'rig').at(-1) ?? null;
}

export async function rigModel(id, { force = false } = {}) {
  const plan = loadAnimationPlan();
  const model = loadModel(id);
  if (!id.startsWith('chr_')) throw new Error(`${id}: only figures (chr_) are rigged`);
  const out = join(rigDir(id), 'rigged.glb');
  if (existsSync(out) && !force) {
    console.log(`[${id}] already rigged (${out}), --force rigs again`);
    return out;
  }
  // the unrigged model: assets/raw/<id>/static.glb (kept from the game file of before the rig)
  const glb = processedPath(model);
  if (!existsSync(glb)) copyFileSync(outputPath(model), glb);
  const body = {
    model_url: `data:model/gltf-binary;base64,${readFileSync(glb).toString('base64')}`,
    animation_type: 'biped',
    skeleton_template: plan.rig.skeleton_template,
    height_meters: model.size_m?.[1] ?? plan.rig.height_m,
    include_fingers: false,
  };
  const task = await run(id, 'rigging', body);
  const o = task.output;
  await download(o.rigged_character_glb_url, out);
  const basic = o.basic_animations ?? {};
  if (basic.walking_glb_url) await download(basic.walking_glb_url, join(rigDir(id), 'walking.glb'));
  if (basic.running_glb_url) await download(basic.running_glb_url, join(rigDir(id), 'running.glb'));
  const { model_url: _, ...request } = body;
  appendTaskLog(id, { stage: 'rig', task_id: task.id, credits: task.consumed_credits, request: { ...request, model: glb.split('/').pop() } });
  console.log(`[${id}] rigged -> ${out}`);
  return out;
}

/** Applies the library actions of the plan (at most 10 per Meshy task) to the reference figure. */
export async function animateReference() {
  const plan = loadAnimationPlan();
  const id = plan.reference;
  const rig = lastRig(id);
  if (!rig) throw new Error(`${id}: rig it first (pp-assets rig ${id})`);
  const ids = plan.clips.filter((c) => c.source === 'library').map((c) => c.action_id);
  const out = [];
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const task = await run(id, 'animations', { rig_task_id: rig.task_id, action_ids: chunk });
    const url = task.output.animation_glb_url ?? task.output.glb_url;
    if (!url) throw new Error(`${id}: animation task ${task.id} has no glb (${JSON.stringify(Object.keys(task.output))})`);
    const path = join(rigDir(id), `library_${i / 10}.glb`);
    await download(url, path);
    appendTaskLog(id, { stage: 'animation', task_id: task.id, credits: task.consumed_credits, request: { action_ids: chunk } });
    out.push(path);
  }
  return out;
}
