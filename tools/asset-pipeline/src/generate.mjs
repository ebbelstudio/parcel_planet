// Meshy stages 1-3: concept image, style alignment, image to 3D.
// Every result is downloaded at once into assets/raw/<id>/ together with a log of
// prompts, parameters and task ids (raw/<id>/tasks.json).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { RAW_DIR, buildPrompt, loadModel, loadStyle } from './config.mjs';
import { createTask, download, waitTask } from './meshy.mjs';

export function rawDir(id) {
  const d = join(RAW_DIR, id);
  mkdirSync(d, { recursive: true });
  return d;
}

export function readTaskLog(id) {
  const p = join(RAW_DIR, id, 'tasks.json');
  return existsSync(p) ? JSON.parse(readFileSync(p, 'utf8')) : { id, steps: [] };
}

export function appendTaskLog(id, step) {
  const log = readTaskLog(id);
  log.steps.push({ ...step, at: new Date().toISOString() });
  writeFileSync(join(RAW_DIR, id, 'tasks.json'), JSON.stringify(log, null, 2) + '\n');
}

const dataUri = (path) => `data:image/png;base64,${readFileSync(path).toString('base64')}`;
const log = (id, msg) => console.log(`[${id}] ${msg}`);

export async function run(id, kind, body) {
  const taskId = await createTask(kind, body);
  log(id, `${kind} task ${taskId} started`);
  let last = -1;
  const task = await waitTask(taskId, (t) => {
    if (t.progress !== last && t.progress % 25 === 0) log(id, `${kind} ${t.status} ${t.progress}%`);
    last = t.progress;
  });
  return task;
}

/**
 * Stage 1 (+2): concept image. With approved anchor references, the concept is
 * restyled with image-to-image against up to max_references anchor concepts.
 */
export async function generateConcept(id, { references = [] } = {}) {
  const style = loadStyle();
  const model = loadModel(id);
  const prompt = buildPrompt(model, style);
  const dir = rawDir(id);
  const body = { ...style.meshy.concept, prompt };
  if (model.category.pose_mode) body.pose_mode = model.category.pose_mode;
  const t1 = await run(id, 'text-to-image', body);
  const conceptPath = join(dir, 'concept.png');
  await download(t1.output.image_urls[0], conceptPath);
  appendTaskLog(id, { stage: 'concept', task_id: t1.id, credits: t1.consumed_credits, request: body });

  const refs = references.slice(0, style.meshy.restyle.max_references);
  if (refs.length === 0) return conceptPath;
  const { max_references: _, ...restyle } = style.meshy.restyle;
  const body2 = {
    ...restyle,
    prompt,
    reference_image_urls: [dataUri(conceptPath), ...refs.map((r) => dataUri(join(RAW_DIR, r, 'concept.png')))],
  };
  const t2 = await run(id, 'image-to-image', body2);
  const styled = join(dir, 'concept_styled.png');
  await download(t2.output.image_urls[0], styled);
  appendTaskLog(id, {
    stage: 'restyle',
    task_id: t2.id,
    credits: t2.consumed_credits,
    references: refs,
    request: { ...body2, reference_image_urls: ['<concept.png>', ...refs] },
  });
  return styled;
}

/** Stage 3: image to 3D from the newest concept image. */
export async function generateModel(id) {
  const style = loadStyle();
  const model = loadModel(id);
  const dir = rawDir(id);
  const image = ['concept_styled.png', 'concept.png'].map((f) => join(dir, f)).find(existsSync);
  if (!image) throw new Error(`${id}: no concept image yet, run 'concept' first`);
  const body = { ...style.meshy.model, target_polycount: model.target_polycount };
  if (model.category.pose_mode) body.pose_mode = model.category.pose_mode;
  const t = await run(id, 'image-to-3d', { ...body, image_url: dataUri(image) });
  const out = join(dir, 'meshy.glb');
  await download(t.output.model_urls.glb, out);
  if (t.output.thumbnail_url) await download(t.output.thumbnail_url, join(dir, 'meshy_thumb.png'));
  appendTaskLog(id, {
    stage: 'model',
    task_id: t.id,
    credits: t.consumed_credits,
    source_image: image.split('/').pop(),
    request: body,
  });
  return out;
}
