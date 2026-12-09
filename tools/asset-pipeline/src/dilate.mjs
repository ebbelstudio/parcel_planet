// Edge padding of base colour textures: texels no triangle samples (the
// background between UV islands) take the colour of the nearest island
// texel. Without it, filtering at an island's rim mixes in the background
// and every edge of a model shows a coloured seam (Keith's screenshot
// 09.12.2026: rainbow rims on all cars).
import sharp from 'sharp';
import { NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';

/// Marks the texels covered by the UV triangles `uvs` (flat [u, v, ...],
/// three points per triangle) in a size x size mask; each triangle grown by
/// one texel so that its rim counts as covered.
export function coverage(uvs, size) {
  const mask = new Uint8Array(size * size);
  for (let t = 0; t + 5 < uvs.length; t += 6) {
    const p = [0, 2, 4].map((k) => {
      const u = uvs[t + k] - Math.floor(uvs[t + k]);
      const v = uvs[t + k + 1] - Math.floor(uvs[t + k + 1]);
      // a texel's centre sits at (i + 0.5) / size
      return [u * size - 0.5, v * size - 0.5];
    });
    const x0 = Math.max(0, Math.floor(Math.min(p[0][0], p[1][0], p[2][0])) - 1);
    const x1 = Math.min(size - 1, Math.ceil(Math.max(p[0][0], p[1][0], p[2][0])) + 1);
    const y0 = Math.max(0, Math.floor(Math.min(p[0][1], p[1][1], p[2][1])) - 1);
    const y1 = Math.min(size - 1, Math.ceil(Math.max(p[0][1], p[1][1], p[2][1])) + 1);
    const area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        if (distToTriangle([x, y], p, area) <= 1.0) mask[y * size + x] = 1;
      }
    }
  }
  return mask;
}

function distToTriangle(q, p, area) {
  if (Math.abs(area) > 1e-9) {
    const s = Math.sign(area);
    let inside = true;
    for (let i = 0; i < 3; i++) {
      const a = p[i], b = p[(i + 1) % 3];
      if (s * ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) < 0) inside = false;
    }
    if (inside) return 0;
  }
  let best = Infinity;
  for (let i = 0; i < 3; i++) {
    const a = p[i], b = p[(i + 1) % 3];
    const d = [b[0] - a[0], b[1] - a[1]];
    const l = d[0] * d[0] + d[1] * d[1];
    const t = l > 0 ? Math.max(0, Math.min(1, ((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l)) : 0;
    best = Math.min(best, Math.hypot(q[0] - a[0] - d[0] * t, q[1] - a[1] - d[1] * t));
  }
  return best;
}

/// Meshy paints the background between islands into the islands' rims as
/// well: covered texels up to `reach` texels from the background that have
/// the background's colour (its most common one) are taken out of `mask`.
export function trimRims(rgba, mask, size, reach = 2, tolerance = 40) {
  const counts = new Map();
  for (let i = 0; i < size * size; i++) {
    if (mask[i]) continue;
    const key = (rgba[i * 4] >> 3) << 10 | (rgba[i * 4 + 1] >> 3) << 5 | rgba[i * 4 + 2] >> 3;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  if (!counts.size) return mask;
  const key = [...counts].sort((a, b) => b[1] - a[1])[0][0];
  const bg = [(key >> 10 & 31) * 8 + 4, (key >> 5 & 31) * 8 + 4, (key & 31) * 8 + 4];
  let near = Uint8Array.from(mask, (m) => 1 - m);
  const out = Uint8Array.from(mask);
  for (let pass = 0; pass < reach; pass++) {
    const next = Uint8Array.from(near);
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const i = y * size + x;
        if (near[i]) continue;
        const touches = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => {
          const nx = x + dx, ny = y + dy;
          return nx >= 0 && ny >= 0 && nx < size && ny < size && near[ny * size + nx];
        });
        if (!touches) continue;
        next[i] = 1;
        const d = Math.hypot(rgba[i * 4] - bg[0], rgba[i * 4 + 1] - bg[1], rgba[i * 4 + 2] - bg[2]);
        if (d < tolerance) out[i] = 0;
      }
    }
    near = next;
  }
  return out;
}

/// Grows the covered texels of `rgba` (size x size x 4) outwards until
/// every texel has a colour: each pass gives an uncovered texel the most
/// common colour of its covered neighbours (4 and diagonal). No mixing, so
/// the padding stays on the palette.
export function dilate(rgba, mask, size) {
  const out = Buffer.from(rgba);
  let done = Uint8Array.from(mask);
  for (let pass = 0; pass < size; pass++) {
    const next = Uint8Array.from(done);
    let grown = 0;
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const i = y * size + x;
        if (done[i]) continue;
        let best = -1, bestCount = 0;
        const counts = new Map();
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const nx = x + dx, ny = y + dy;
            if ((dx || dy) && nx >= 0 && ny >= 0 && nx < size && ny < size && done[ny * size + nx]) {
              const j = ny * size + nx;
              const key = out[j * 4] << 16 | out[j * 4 + 1] << 8 | out[j * 4 + 2];
              const c = (counts.get(key) ?? 0) + 1;
              counts.set(key, c);
              if (c > bestCount) best = j, bestCount = c;
            }
          }
        }
        if (best >= 0) {
          for (let c = 0; c < 4; c++) out[i * 4 + c] = out[best * 4 + c];
          next[i] = 1;
          grown++;
        }
      }
    }
    done = next;
    if (!grown) break;
  }
  return out;
}

/// Pads the base colour texture of the glTF file at `path` in place.
/// Returns the share of texels that were background.
export async function dilateFile(path) {
  const io = new NodeIO().registerExtensions(ALL_EXTENSIONS);
  const doc = await io.read(path);
  const root = doc.getRoot();
  let background = 0;
  for (const tex of root.listTextures()) {
    const users = root.listMaterials().filter((m) => m.getBaseColorTexture() === tex);
    if (!users.length) continue;
    const uvs = [];
    for (const mesh of root.listMeshes()) {
      for (const prim of mesh.listPrimitives()) {
        if (!users.includes(prim.getMaterial())) continue;
        const uv = prim.getAttribute('TEXCOORD_0');
        if (!uv) continue;
        const idx = prim.getIndices();
        const count = idx ? idx.getCount() : uv.getCount();
        const e = [0, 0];
        for (let k = 0; k < count; k++) {
          uv.getElement(idx ? idx.getScalar(k) : k, e);
          uvs.push(e[0], e[1]);
        }
      }
    }
    const { data, info } = await sharp(Buffer.from(tex.getImage())).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
    if (info.width !== info.height) throw new Error(`${path}: texture not square`);
    const size = info.width;
    const mask = trimRims(data, coverage(uvs, size), size);
    background = 1 - mask.reduce((a, b) => a + b, 0) / mask.length;
    const padded = dilate(data, mask, size);
    const png = await sharp(padded, { raw: { width: size, height: size, channels: 4 } }).removeAlpha().png({ palette: false }).toBuffer();
    tex.setImage(new Uint8Array(png));
  }
  await io.write(path, doc);
  return background;
}
