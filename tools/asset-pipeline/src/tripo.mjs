// Tripo Studio models (Keith, 08.12.2026: all new models come from Tripo).
// Tripo runs through Claude's Tripo MCP connection on Keith's personal Studio account,
// so there is no API key and no HTTP client here: `tripoRequest` builds the request
// Claude sends, `importTripo` takes the GLB Tripo delivered, turns it to the house
// frame and logs it, `fitKit` places a kit module on the grid.
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { PIPELINE_DIR, REPO, buildPrompt, loadModel, loadStyle } from './config.mjs';
import { appendTaskLog, rawDir } from './generate.mjs';

export const BLENDER = process.env.PP_BLENDER ?? '/Applications/Blender.app/Contents/MacOS/Blender';
const BLENDER_DIR = join(REPO, 'tools/asset-pipeline/blender');

export function loadTripo() {
  return JSON.parse(readFileSync(join(PIPELINE_DIR, 'tripo.json'), 'utf8'));
}

/** The most specific negative prompt: model id, then bld_kit_<kind>, then default. */
export function negativePrompt(model, tripo = loadTripo()) {
  const keys = [model.id];
  if (model.kit) keys.push(`bld_kit_${model.kit.kind}`);
  keys.push('default');
  return tripo.negative[keys.find((k) => tripo.negative[k] !== undefined)];
}

/** Arguments of tripo_text_to_model for one template. */
export function tripoRequest(id, { tripo = loadTripo(), style = loadStyle() } = {}) {
  const model = loadModel(id);
  return {
    ...tripo.request,
    prompt_text: tripo.prompts[id] ?? buildPrompt(model, style),
    negative_prompt_text: negativePrompt(model, tripo),
    face_limit: model.kit ? Math.max(tripo.request.face_limit, model.triangles[1]) : tripo.request.face_limit,
  };
}

function blender(script, args) {
  return execFileSync(BLENDER, ['--background', '--python', join(BLENDER_DIR, script), '--', ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    maxBuffer: 64 << 20,
  });
}

/**
 * Copies a delivered Tripo GLB to assets/raw/<id>/tripo_raw.glb (an earlier one is kept
 * as tripo_raw_vN.glb), writes tripo.glb turned to the house frame and logs the step.
 * The signed download URL never goes into a file: download it first, pass the path.
 */
export function importTripo(id, glb, { task, model, credits } = {}) {
  const tripo = loadTripo();
  const dir = rawDir(id);
  const raw = join(dir, 'tripo_raw.glb');
  if (existsSync(raw)) {
    let n = 1;
    while (existsSync(join(dir, `tripo_raw_v${n}.glb`))) n++;
    copyFileSync(raw, join(dir, `tripo_raw_v${n}.glb`));
  }
  copyFileSync(glb, raw);
  const oriented = join(dir, 'tripo.glb');
  blender('tripo_orient.py', [raw, oriented, tripo.front]);
  appendTaskLog(id, {
    stage: 'tripo',
    task_id: task,
    model_id: model,
    credits: credits ?? tripo.credits_per_model,
    credits_estimated: credits === undefined,
    request: tripoRequest(id, { tripo }),
  });
  return oriented;
}

/** tripo_budget.py: assets/raw/<id>/tripo.glb -> tripo_fit.glb with at most the template's target_polycount triangles; `ground_plate` in the template removes Tripo's shadow plate. */
export function fitBudget(id) {
  const model = loadModel(id);
  const src = join(rawDir(id), 'tripo.glb');
  if (!existsSync(src)) throw new Error(`no ${src}: run tripo-import first`);
  const out = join(rawDir(id), 'tripo_fit.glb');
  const log = blender('tripo_budget.py', [src, out, String(model.target_polycount), ...(model.ground_plate ? ['plate'] : [])]);
  const line = log.split('\n').find((l) => l.startsWith('TRIPO_BUDGET '));
  if (!line) throw new Error(`tripo_budget.py wrote no result:\n${log.slice(-2000)}`);
  const [, before, after] = line.split(' ');
  return { id, before: Number(before), after: Number(after), out };
}

/** kit_fit.py on assets/raw/<id>/tripo.glb -> assets/models/kit/<id>.glb and .blend. */
export function fitKit(id) {
  if (!loadModel(id).kit) throw new Error(`${id} is no kit module (no block "kit")`);
  const src = join(rawDir(id), 'tripo.glb');
  if (!existsSync(src)) throw new Error(`no ${src}: run tripo-import first`);
  const out = blender('kit_fit.py', [src, id]);
  const line = out.split('\n').find((l) => l.startsWith('KIT_FIT '));
  if (!line) throw new Error(`kit_fit.py wrote no result:\n${out.slice(-2000)}`);
  const result = JSON.parse(line.slice(8));
  writeFileSync(join(rawDir(id), 'kit_fit.json'), JSON.stringify(result, null, 2) + '\n');
  return result;
}

/**
 * A figure Tripo rigged (assets/raw/<id>/tripo_rigged.glb, Mixamo bone names) becomes
 * the rig the clip pipeline reads, assets/raw/<id>/rig/rigged.glb: tripo_rig_fit.py
 * turns it to the house frame, folds the fingers into the hands and thins the mesh,
 * then the texture is snapped to the palette like in `process`.
 */
export async function fitRig(id) {
  const model = loadModel(id);
  const src = join(rawDir(id), 'tripo_rigged.glb');
  if (!existsSync(src)) throw new Error(`${id}: no tripo_rigged.glb in ${rawDir(id)}`);
  const rigHeight = JSON.parse(readFileSync(join(PIPELINE_DIR, 'animation.json'), 'utf8')).rig.height_m;
  const dir = join(rawDir(id), 'rig');
  mkdirSync(dir, { recursive: true });
  const out = join(dir, 'rigged.glb');
  const line = blender('tripo_rig_fit.py', [src, out, String(model.target_polycount), String(rigHeight)]).split('\n').find((l) => l.startsWith('RIG_FIT'));
  if (!line) throw new Error(`${id}: tripo_rig_fit.py reported nothing`);
  const [, triangles, bones] = line.split(' ').map(Number);
  const { default: sharp } = await import('sharp');
  const { io } = await import('./mesh.mjs');
  const { Palette } = await import('./palette.mjs');
  const { remapColors } = await import('./process.mjs');
  const palette = Palette.load();
  const size = model.texture_size ?? loadStyle().post.texture_size;
  const doc = await io().read(out);
  for (const texture of doc.getRoot().listTextures()) {
    const { data, info } = await sharp(Buffer.from(texture.getImage())).resize(size, size, { kernel: 'lanczos3' }).removeAlpha().raw().toBuffer({ resolveWithObject: true });
    palette.snapPixels(data, info.channels);
    remapColors(data, info.channels, palette, model.palette_remap);
    texture.setImage(await sharp(data, { raw: { width: info.width, height: info.height, channels: info.channels } }).png({ palette: false }).toBuffer()).setMimeType('image/png');
  }
  await io().write(out, doc);
  appendTaskLog(id, { step: 'tripo-rig', source: 'tripo_rigged.glb', triangles, bones });
  const { writeMeta } = await import('./meta.mjs');
  writeMeta(model, { rotate_y_deg: 0, scale: [1, 1, 1] });
  return { id, triangles, bones, out };
}
