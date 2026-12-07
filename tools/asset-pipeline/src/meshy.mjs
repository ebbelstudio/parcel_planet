// Minimal Meshy API v2 client (https://docs.meshy.ai/api/v2/llms.txt).
// The API key is read at run time from the macOS keychain (service "meshy-api-key")
// or from MESHY_API_KEY. It is never written to disk or logged.
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';

const BASE = 'https://api.meshy.ai/openapi/v2';
let cachedKey;

function apiKey() {
  if (cachedKey) return cachedKey;
  if (process.env.MESHY_API_KEY) return (cachedKey = process.env.MESHY_API_KEY.trim());
  try {
    cachedKey = execFileSync('security', ['find-generic-password', '-s', 'meshy-api-key', '-w'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
  } catch {
    throw new Error('no Meshy API key: store it with `security add-generic-password -a "$USER" -s meshy-api-key -w`');
  }
  return cachedKey;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function request(method, path, body) {
  for (let attempt = 0; ; attempt++) {
    const res = await fetch(`${BASE}${path}`, {
      method,
      headers: { Authorization: `Bearer ${apiKey()}`, 'Content-Type': 'application/json' },
      body: body ? JSON.stringify(body) : undefined,
    });
    if (res.status === 429 && attempt < 6) {
      const wait = Number(res.headers.get('retry-after') ?? 10);
      await sleep(wait * 1000);
      continue;
    }
    const text = await res.text();
    if (!res.ok) throw new Error(`Meshy ${method} ${path} -> ${res.status}: ${text.slice(0, 500)}`);
    return { json: text ? JSON.parse(text) : null, retryAfter: Number(res.headers.get('retry-after') ?? 5) };
  }
}

/** Creates a task and returns its id. kind: text-to-image | image-to-image | image-to-3d | rigging | animation */
export async function createTask(kind, body) {
  const { json } = await request('POST', `/${kind}`, body);
  const id = json?.id ?? json?.result;
  if (!id) throw new Error(`Meshy ${kind}: no task id in response`);
  return id;
}

/** Polls until the task is finished. Returns the task object; throws on FAILED/CANCELED. */
export async function waitTask(id, onProgress = () => {}) {
  for (;;) {
    const { json: task, retryAfter } = await request('GET', `/tasks/${id}`);
    onProgress(task);
    if (task.status === 'SUCCEEDED') return task;
    if (task.status === 'FAILED' || task.status === 'CANCELED') {
      throw new Error(`Meshy task ${id} ${task.status}: ${JSON.stringify(task.task_error)}`);
    }
    await sleep(Math.max(3, retryAfter) * 1000);
  }
}

export async function download(url, path) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`download ${res.status} for ${path}`);
  writeFileSync(path, Buffer.from(await res.arrayBuffer()));
  return path;
}
