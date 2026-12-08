// Paths and template loading. All tunable values live in assets/pipeline/, never here.
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const here = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(here, '../../..');
export const PIPELINE_DIR = join(REPO, 'assets/pipeline');
export const MODELS_DIR = join(REPO, 'assets/models');
// Raw Meshy downloads. Meshy deletes task outputs after 3 days, so this is the only copy.
// They always live in the main checkout, never in a worktree: worktrees are removed
// after their merge, and with them everything git ignores (lost on 08.12.2026).
// PP_RAW_DIR overrides the place.
export const RAW_DIR = process.env.PP_RAW_DIR ?? join(mainCheckout(), 'assets/raw');
export const SHEETS_DIR = join(REPO, 'assets/contact-sheets');

function mainCheckout() {
  try {
    const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {
      cwd: REPO,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
    return dirname(common);
  } catch {
    return REPO;
  }
}

const readJson = (p) => JSON.parse(readFileSync(p, 'utf8'));

export function loadStyle() {
  return readJson(join(PIPELINE_DIR, 'style.json'));
}

export function loadCategory(prefix) {
  const p = join(PIPELINE_DIR, 'categories', `${prefix}.json`);
  if (!existsSync(p)) throw new Error(`unknown category '${prefix}' (no ${p})`);
  return readJson(p);
}

export function listModelIds() {
  return readdirSync(join(PIPELINE_DIR, 'models'))
    .filter((f) => f.endsWith('.json'))
    .map((f) => f.slice(0, -5))
    .sort();
}

export function loadModel(id) {
  const p = join(PIPELINE_DIR, 'models', `${id}.json`);
  if (!existsSync(p)) throw new Error(`unknown model '${id}' (no ${p})`);
  const model = readJson(p);
  if (model.id !== id) throw new Error(`${p}: id '${model.id}' does not match file name`);
  // A model may add sockets and required materials to those of its category (e.g. shops).
  const cat = loadCategory(id.split('_')[0]);
  // Large vehicles (ships, planes, trains) keep the prefix but bring their own budget and
  // moving parts instead of four wheels (spec "Polygonbudget").
  const category = {
    ...cat,
    triangles: model.triangles ?? cat.triangles,
    required_nodes: model.required_nodes ?? cat.required_nodes,
    // ships must not inherit "visible separate wheels" from the vehicle suffix
    suffix: model.suffix ?? cat.suffix,
    sockets: { ...cat.sockets, ...model.sockets },
    required_materials: [...new Set([...cat.required_materials, ...(model.required_materials ?? [])])],
  };
  return { ...model, category };
}

/** Full prompt = object part + category suffix + fixed style part. */
export function buildPrompt(model, style) {
  return `${model.object}, ${model.category.suffix}, ${style.style}`;
}
