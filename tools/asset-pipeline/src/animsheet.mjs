// Animation contact sheet (docs/specs/animation.md, "Abnahme"): figures in rows, one column
// per clip, every clip held at a fixed share of its length, as the game plays the shared
// clips on each figure (same bone names, each figure lifted by its lift_m).
import { join } from 'node:path';
import { readFileSync } from 'node:fs';
import sharp from 'sharp';
import { SHEETS_DIR, loadModel } from './config.mjs';
import { ANIM_DIR } from './clips.mjs';
import { io } from './mesh.mjs';
import { Palette } from './palette.mjs';
import { outputPath } from './process.mjs';
import { renderTris } from './sheet.mjs';
import { sampleAt, skinnedTriangles } from './skin.mjs';

const TILE = 360;
export const GALLERY = ['chr_poor_f_a', 'chr_poor_m_c', 'chr_mid_f_a', 'chr_mid_m_g', 'chr_rich_f_d', 'chr_rich_m_e'];

/** Poses `figure` (a document) with `clip` of the shared clip file at time t. */
export function poseFigure(figure, clip, t) {
  const nodes = new Map(figure.getRoot().listNodes().map((n) => [n.getName(), n]));
  for (const ch of clip.listChannels()) {
    const node = nodes.get(ch.getTargetNode().getName());
    if (!node) continue;
    const v = sampleAt(ch.getSampler(), ch.getTargetPath(), t);
    if (ch.getTargetPath() === 'rotation') node.setRotation(v);
    else if (ch.getTargetPath() === 'translation') node.setTranslation(v);
  }
}

export async function renderAnimSheet(ids = GALLERY, { hold = 0.35, out } = {}) {
  const table = JSON.parse(readFileSync(join(ANIM_DIR, 'clips.json'), 'utf8'));
  const clipsDoc = await io().read(join(ANIM_DIR, 'clips.glb'));
  const clips = clipsDoc.getRoot().listAnimations();
  const bg = Palette.load().colors[Palette.load().byId.get('light')].hex;
  const labelH = 34;
  const label = (text) =>
    Buffer.from(`<svg width="${TILE}" height="${labelH}" xmlns="http://www.w3.org/2000/svg"><text x="8" y="23" font-family="Helvetica, Arial" font-size="18" fill="#3B2F3A">${text}</text></svg>`);
  const composites = [];
  for (const [c, clip] of clips.entries()) composites.push({ input: label(clip.getName()), left: (c + 1) * TILE, top: 0 });
  for (const [r, id] of ids.entries()) {
    const top = labelH + r * TILE;
    composites.push({ input: label(id), left: 0, top: top + TILE / 2 });
    const path = outputPath(loadModel(id));
    for (const [c, clip] of clips.entries()) {
      const doc = await io().read(path);
      const info = table.clips.find((x) => x.name === clip.getName());
      poseFigure(doc, clip, hold * info.length_s);
      const lift = table.lift_m[id] ?? 0;
      const skinned = await skinnedTriangles(doc);
      const tris = skinned.tris.map((t) => ({ ...t, p: t.p.map(([x, y, z]) => [x, y + lift, z]) }));
      const textures = skinned.textures;
      composites.push({ input: await renderTris(tris, textures, { yawDeg: 35, pitchDeg: 20 }), left: (c + 1) * TILE, top });
    }
  }
  const file = out ?? join(SHEETS_DIR, `sheet_${new Date().toISOString().slice(0, 10)}_animations.png`);
  await sharp({ create: { width: (clips.length + 1) * TILE, height: labelH + ids.length * TILE, channels: 3, background: bg } })
    .composite(composites)
    .png()
    .toFile(file);
  return file;
}
