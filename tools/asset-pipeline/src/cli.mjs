#!/usr/bin/env node
// pp-assets <command> [ids...]   (no ids = all models in assets/pipeline/models)
//   concept   Meshy text-to-image (+ image-to-image with --refs a,b)
//   model     Meshy image-to-3d from the concept image
//   process   post-process raw glb -> assets/models/<prefix>/<id>_vNN.glb + meta
//   check     run the acceptance checks and print the report
//   sheet     render the contact sheet
//   decals    render assets/decals/src/*.svg to palette PNGs
//   terrain   render tileable ground textures to assets/terrain/<type>.png
import { listModelIds } from './config.mjs';

const [cmd, ...rest] = process.argv.slice(2);
const flags = Object.fromEntries(
  rest.filter((a) => a.startsWith('--')).map((a) => {
    const [k, v = 'true'] = a.slice(2).split('=');
    return [k, v];
  }),
);
const ids = rest.filter((a) => !a.startsWith('--'));
const targets = ids.length ? ids : listModelIds();

async function forEachParallel(fn) {
  const results = await Promise.allSettled(targets.map(fn));
  let failed = 0;
  results.forEach((r, i) => {
    if (r.status === 'rejected') {
      failed++;
      console.error(`[${targets[i]}] FAILED: ${r.reason?.message ?? r.reason}`);
    }
  });
  if (failed) process.exitCode = 1;
}

switch (cmd) {
  case 'concept': {
    const { generateConcept } = await import('./generate.mjs');
    const references = flags.refs ? flags.refs.split(',') : [];
    await forEachParallel((id) => generateConcept(id, { references }));
    break;
  }
  case 'model': {
    const { generateModel } = await import('./generate.mjs');
    await forEachParallel((id) => generateModel(id));
    break;
  }
  case 'process': {
    const { processModel } = await import('./process.mjs');
    await forEachParallel((id) => processModel(id, { rotateY: Number(flags.rotate ?? NaN) }));
    break;
  }
  case 'check': {
    const { checkModel, printReport } = await import('./check.mjs');
    for (const id of targets) {
      const report = await checkModel(id);
      printReport(report);
      if (!report.ok) process.exitCode = 1;
    }
    break;
  }
  case 'decals': {
    const { listDecals, renderDecal } = await import('./decals.mjs');
    for (const name of ids.length ? ids : listDecals()) console.log(await renderDecal(name));
    break;
  }
  case 'terrain': {
    const { loadTerrain, renderTerrain } = await import('./terrain.mjs');
    for (const type of ids.length ? ids : Object.keys(loadTerrain().types)) console.log(await renderTerrain(type));
    break;
  }
  case 'sheet': {
    const { renderSheet } = await import('./sheet.mjs');
    console.log(await renderSheet(targets, flags.out));
    break;
  }
  default:
    console.error('usage: pp-assets concept|model|process|check|decals|terrain|sheet [ids...] [--refs=a,b] [--rotate=deg]');
    process.exitCode = 2;
}
