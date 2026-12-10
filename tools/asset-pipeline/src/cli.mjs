#!/usr/bin/env node
// pp-assets <command> [ids...]   (no ids = all models in assets/pipeline/models)
//   concept   Meshy text-to-image (+ image-to-image with --refs a,b)
//   model     Meshy image-to-3d from the concept image
//   process   post-process raw glb -> assets/models/<prefix>/<id>_vNN.glb + meta
//   check     run the acceptance checks and print the report
//   sheet     render the contact sheet
//   decals    render assets/decals/src/*.svg to palette PNGs
//   terrain   render tileable ground textures to assets/terrain/<type>.png
//   rig       Meshy rigging of figures (chr_) into assets/raw/<id>/rig/ (--force rigs again)
//   clips     carry the reference clips over to every rigged figure -> assets/anim/chr/<id>.glb
//   animsheet animation contact sheet: figures x clips (default: the gallery figures)
//   doors     cut the doors of assets/pipeline/doors.json out of vehicle models (in place), door sheet
//   animate   Meshy library clips of assets/pipeline/animation.json on the reference figure
//   tripo-prompt  print the tripo_text_to_model request of a template (Tripo runs over Claude's MCP)
//   tripo-import <id> <file.glb> [--task=..] [--model=..] [--credits=n]  raw copy, turned to +Z, logged
//   dilate    fill the background between UV islands of finished models (in place; ids or --dir=veh)
//   tripo-fit <id>...  tripo_budget.py: assets/raw/<id>/tripo.glb -> tripo_fit.glb within target_polycount
//   tripo-rig <id>...  tripo_rig_fit.py: assets/raw/<id>/tripo_rigged.glb -> rig/rigged.glb for `clips`
//   kit       kit_fit.py: assets/raw/<id>/tripo.glb -> assets/models/kit/<id>.glb and .blend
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
  case 'rig': {
    const { rigModel } = await import('./rig.mjs');
    const figures = ids.length ? ids : targets.filter((id) => id.startsWith('chr_'));
    // a few at a time: Meshy limits the tasks that run at once
    const queue = [...figures];
    const worker = async () => {
      for (let id; (id = queue.shift()); ) {
        try { await rigModel(id, { force: flags.force === 'true' }); } catch (e) { console.error(`[${id}] FAILED: ${e.message}`); process.exitCode = 1; }
      }
    };
    await Promise.all(Array.from({ length: Number(flags.parallel ?? 4) }, worker));
    break;
  }
  case 'animate': {
    const { animateReference } = await import('./rig.mjs');
    console.log((await animateReference()).join('\n'));
    break;
  }
  case 'dilate': {
    const { dilateFile } = await import('./dilate.mjs');
    const { readdirSync } = await import('node:fs');
    const { join } = await import('node:path');
    const { MODELS_DIR } = await import('./config.mjs');
    const { loadModel } = await import('./config.mjs');
    const { outputPath } = await import('./process.mjs');
    const files = flags.dir
      ? readdirSync(join(MODELS_DIR, flags.dir)).filter((f) => f.endsWith('.glb')).map((f) => join(MODELS_DIR, flags.dir, f))
      : targets.map((id) => outputPath(loadModel(id)));
    for (const f of files) console.log(`${f.split('/').pop()}: background ${(100 * (await dilateFile(f))).toFixed(0)} % filled`);
    break;
  }
  case 'doors': {
    const { cutDoors, loadDoorPlan, doorsFor } = await import('./doors.mjs');
    const { loadModel } = await import('./config.mjs');
    const { outputPath } = await import('./process.mjs');
    const plan = loadDoorPlan();
    const cars = targets.filter((id) => doorsFor(id, plan).length);
    await Promise.all(cars.map(async (id) => console.log(`[${id}] doors: ${(await cutDoors(id, outputPath(loadModel(id)), plan)).join(', ')}`)));
    const { renderDoorSheet } = await import('./doors.mjs');
    const { SHEETS_DIR } = await import('./config.mjs');
    console.log(await renderDoorSheet(cars, `${SHEETS_DIR}/sheet_${new Date().toISOString().slice(0, 10)}_doors.png`));
    break;
  }
  case 'clips': {
    const { buildClips } = await import('./clips.mjs');
    const figures = ids.length ? ids : targets.filter((id) => id.startsWith('chr_'));
    console.log((await buildClips(figures)).join('\n'));
    break;
  }
  case 'animsheet': {
    const { renderAnimSheet } = await import('./animsheet.mjs');
    console.log(await renderAnimSheet(ids.length ? ids : undefined, { hold: Number(flags.hold ?? 0.35), out: flags.out }));
    break;
  }
  case 'tripo-prompt': {
    const { tripoRequest } = await import('./tripo.mjs');
    for (const id of targets) console.log(JSON.stringify({ id, ...tripoRequest(id) }, null, 2));
    break;
  }
  case 'tripo-import': {
    const [id, glb] = ids;
    if (!id || !glb) {
      console.error('usage: pp-assets tripo-import <id> <file.glb> [--task=..] [--model=..] [--credits=n]');
      process.exitCode = 2;
      break;
    }
    const { importTripo } = await import('./tripo.mjs');
    const credits = flags.credits === undefined ? undefined : Number(flags.credits);
    console.log(importTripo(id, glb, { task: flags.task, model: flags.model, credits }));
    break;
  }
  case 'tripo-fit': {
    const { fitBudget } = await import('./tripo.mjs');
    for (const id of ids) console.log(JSON.stringify(fitBudget(id)));
    break;
  }
  case 'tripo-rig': {
    const { fitRig } = await import('./tripo.mjs');
    for (const id of ids) console.log(JSON.stringify(await fitRig(id)));
    break;
  }
  case 'kit': {
    const { fitKit } = await import('./tripo.mjs');
    const kitIds = ids.length ? ids : targets.filter((id) => id.startsWith('bld_kit_'));
    for (const id of kitIds) console.log(JSON.stringify(fitKit(id)));
    break;
  }
  case 'sheet': {
    const { renderSheet } = await import('./sheet.mjs');
    console.log(await renderSheet(targets, flags.out));
    break;
  }
  default:
    console.error('usage: pp-assets concept|model|process|check|decals|terrain|sheet|tripo-prompt|tripo-import|kit [ids...] [--refs=a,b] [--rotate=deg]');
    process.exitCode = 2;
}
