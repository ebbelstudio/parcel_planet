// Contact sheet of the procedural pieces written by `pp-procgen gallery <dir>`.
// Usage: node tools/procgen-sheet/sheet.mjs <dir> <out.png> [filter]
// Reuses the software renderer of the asset pipeline (35 degrees from above),
// so procedural pieces look exactly like the Meshy models on their sheets.
import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { createRequire } from 'node:module';
import { renderModel } from '../asset-pipeline/src/sheet.mjs';

// sharp lives in the asset pipeline's node_modules (npm ci there first)
const sharp = createRequire(new URL('../asset-pipeline/package.json', import.meta.url))('sharp');

const [dir, out, filter = ''] = process.argv.slice(2);
if (!dir || !out) {
  console.error('usage: node tools/procgen-sheet/sheet.mjs <dir> <out.png> [filter]');
  process.exit(2);
}
const TILE = 360, COLS = 6, LABEL = 30;
const files = readdirSync(dir).filter((f) => f.endsWith('.glb') && f.includes(filter)).sort();
const rows = Math.ceil(files.length / COLS);
const composites = [];
for (const [i, f] of files.entries()) {
  const left = (i % COLS) * TILE, top = Math.floor(i / COLS) * (TILE + LABEL);
  composites.push({ input: await renderModel(join(dir, f), { yawDeg: 35 }), left, top: top + LABEL });
  const text = f.replace(/\.glb$/, '');
  composites.push({
    input: Buffer.from(`<svg width="${TILE}" height="${LABEL}" xmlns="http://www.w3.org/2000/svg"><text x="8" y="21" font-family="Helvetica, Arial" font-size="16" fill="#3B2F3A">${text}</text></svg>`),
    left, top,
  });
}
await sharp({ create: { width: COLS * TILE, height: rows * (TILE + LABEL), channels: 3, background: '#FFF8EC' } })
  .composite(composites).png().toFile(out);
console.log(`${files.length} pieces -> ${out}`);
