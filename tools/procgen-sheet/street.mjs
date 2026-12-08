// Street scene: several glb models side by side in one wide picture, to
// compare procedural houses with Meshy models in a row.
// Usage: node tools/procgen-sheet/street.mjs <out.png> <width> <height> [--yaw=N] <glb>[@x,z[,yawDeg]] ...
// Without a position, models line up along X wall to wall in the order given.
import { createRequire } from 'node:module';
import { bbox, collectTriangles, faceColor, io, sampleTexture, trisPoints } from '../asset-pipeline/src/mesh.mjs';
import { Palette, hexToRgb } from '../asset-pipeline/src/palette.mjs';

const sharp = createRequire(new URL('../asset-pipeline/package.json', import.meta.url))('sharp');
const args = process.argv.slice(2);
const [out, width, height] = [args[0], Number(args[1]), Number(args[2])];
let yawDeg = 25;
const items = [];
for (const a of args.slice(3)) {
  if (a.startsWith('--yaw=')) yawDeg = Number(a.slice(6));
  else {
    const [path, pos] = a.split('@');
    items.push({ path, pos: pos ? pos.split(',').map(Number) : null });
  }
}
if (!out || !width || !height || !items.length) {
  console.error('usage: node tools/procgen-sheet/street.mjs <out.png> <width> <height> [--yaw=N] <glb>[@x,z[,yawDeg]] ...');
  process.exit(2);
}
const tris = [], textures = new Map();
let cursor = 0;
for (const { path, pos } of items) {
  const r = await collectTriangles(await io().read(path));
  r.textures.forEach((v, k) => textures.set(k, v));
  const box = bbox(trisPoints(r.tris));
  let move;
  if (pos) {
    const a = ((pos[2] ?? 0) * Math.PI) / 180, [c, s] = [Math.cos(a), Math.sin(a)];
    move = (p) => [p[0] * c + p[2] * s + pos[0], p[1], -p[0] * s + p[2] * c + pos[1]];
  } else {
    // wall to wall: left edge at the cursor, fronts on one line
    const dx = cursor - (box.center[0] - box.size[0] / 2), dz = -(box.center[2] + box.size[2] / 2);
    cursor += box.size[0];
    move = (p) => [p[0] + dx, p[1], p[2] + dz];
  }
  tris.push(...r.tris.map((t) => ({ ...t, p: t.p.map(move) })));
}
const SS = 2, W = width * SS, H = height * SS;
const palette = Palette.load();
const bg = hexToRgb(palette.colors[palette.byId.get('light')].hex);
const shadowCol = hexToRgb(palette.colors[palette.byId.get('shadow')].hex);
const yaw = (yawDeg * Math.PI) / 180, pitch = (35 * Math.PI) / 180;
const d = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
const right = [Math.cos(yaw), 0, -Math.sin(yaw)];
const up = [d[1] * right[2] - d[2] * right[1], d[2] * right[0] - d[0] * right[2], d[0] * right[1] - d[1] * right[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const proj = tris.map((t) => t.p.map((p) => [dot(p, right), dot(p, up), dot(p, d)]));
const pb = bbox(proj.flat());
const scale = 0.94 * Math.min(W / pb.size[0], H / pb.size[1]);
const ox = W / 2 - pb.center[0] * scale, oy = H / 2 + pb.center[1] * scale;
const img = Buffer.alloc(W * H * 3);
for (let i = 0; i < W * H; i++) img.set(bg, i * 3);
const zbuf = new Float32Array(W * H).fill(-Infinity);
const sun = [0.45, 0.8, 0.4].map((x) => x / Math.hypot(0.45, 0.8, 0.4));
tris.forEach((t, ti) => {
  const s = proj[ti].map(([x, y, z]) => [ox + x * scale, oy - y * scale, z]);
  const [a, b, c] = t.p;
  const n = [
    (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
    (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
  ];
  const light = 0.55 + 0.45 * Math.max(0, dot(n, sun) / (Math.hypot(...n) || 1));
  const tex = textures.get(t.material);
  const shade = (col) => col.map((v, k) => Math.round(shadowCol[k] + (v - shadowCol[k]) * light));
  const flat = shade(faceColor(t, textures));
  const minX = Math.max(0, Math.floor(Math.min(s[0][0], s[1][0], s[2][0]))), maxX = Math.min(W - 1, Math.ceil(Math.max(s[0][0], s[1][0], s[2][0])));
  const minY = Math.max(0, Math.floor(Math.min(s[0][1], s[1][1], s[2][1]))), maxY = Math.min(H - 1, Math.ceil(Math.max(s[0][1], s[1][1], s[2][1])));
  const area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
  if (Math.abs(area) < 1e-9) return;
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5, py = y + 0.5;
      const w0 = ((s[1][0] - px) * (s[2][1] - py) - (s[2][0] - px) * (s[1][1] - py)) / area;
      const w1 = ((s[2][0] - px) * (s[0][1] - py) - (s[0][0] - px) * (s[2][1] - py)) / area;
      const w2 = 1 - w0 - w1;
      if (w0 < 0 || w1 < 0 || w2 < 0) continue;
      const z = w0 * s[0][2] + w1 * s[1][2] + w2 * s[2][2];
      const i = y * W + x;
      if (z <= zbuf[i]) continue;
      zbuf[i] = z;
      if (tex && t.uv) {
        const u = w0 * t.uv[0][0] + w1 * t.uv[1][0] + w2 * t.uv[2][0], v = w0 * t.uv[0][1] + w1 * t.uv[1][1] + w2 * t.uv[2][1];
        img.set(shade(sampleTexture(tex, u, v)), i * 3);
      } else img.set(flat, i * 3);
    }
  }
});
await sharp(img, { raw: { width: W, height: H, channels: 3 } }).resize(width, height).png().toFile(out);
console.log(`${items.length} models, ${tris.length} triangles -> ${out}`);
