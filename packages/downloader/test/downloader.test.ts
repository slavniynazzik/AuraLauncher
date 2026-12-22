import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { createServer, type Server } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  DownloadError,
  downloadBatch,
  downloadFile,
  hashFile,
  runPool,
  verifyFile,
} from '../src/index';

const PAYLOAD = Buffer.from('AuraCraft downloader test payload \u{1F680}', 'utf8');
const SHA1 = createHash('sha1').update(PAYLOAD).digest('hex');
const SHA256 = createHash('sha256').update(PAYLOAD).digest('hex');

let server: Server;
let baseUrl = '';
let tempRoot = '';
const hits: Record<string, number> = {};

beforeAll(async () => {
  tempRoot = await mkdtemp(join(tmpdir(), 'aura-dl-'));
  server = createServer((req, res) => {
    const path = req.url ?? '/';
    hits[path] = (hits[path] ?? 0) + 1;
    if (path === '/file') {
      res.writeHead(200, { 'content-length': String(PAYLOAD.length), 'content-type': 'application/octet-stream' });
      res.end(PAYLOAD);
      return;
    }
    if (path === '/bad-hash') {
      res.writeHead(200, { 'content-length': String(PAYLOAD.length) });
      res.end(PAYLOAD);
      return;
    }
    if (path === '/truncated') {
      res.writeHead(200, { 'content-length': String(PAYLOAD.length + 10) });
      res.end(PAYLOAD);
      return;
    }
    if (path.startsWith('/batch/')) {
      const body = Buffer.from(`batch:${path}`);
      res.writeHead(200, { 'content-length': String(body.length) });
      res.end(body);
      return;
    }
    res.writeHead(404);
    res.end('not found');
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('no address');
  baseUrl = `http://127.0.0.1:${address.port}`;
});

afterAll(async () => {
  await new Promise<void>((resolve) => server.close(() => resolve()));
  await rm(tempRoot, { recursive: true, force: true });
});

describe('downloadFile', () => {
  it('downloads, verifies a hash and creates parent directories', async () => {
    const dest = join(tempRoot, 'nested', 'dir', 'file.bin');
    const progress: number[] = [];
    const created = await downloadFile(
      { url: `${baseUrl}/file`, dest, hash: { algorithm: 'sha1', value: SHA1 }, size: PAYLOAD.length },
      { retries: 1, onBytes: (received) => progress.push(received) },
    );
    expect(created).toBe(true);
    expect(await readFile(dest)).toEqual(PAYLOAD);
    expect(await hashFile(dest, 'sha1')).toBe(SHA1);
    expect(progress.at(-1)).toBe(PAYLOAD.length);
    expect(await verifyFile(dest, { algorithm: 'sha1', value: SHA1 }, PAYLOAD.length)).toBe(true);
  });

  it('does not re-download an already valid file', async () => {
    const dest = join(tempRoot, 'cached.bin');
    await writeFile(dest, PAYLOAD);
    const before = hits['/file'] ?? 0;
    const created = await downloadFile(
      { url: `${baseUrl}/file`, dest, hash: { algorithm: 'sha256', value: SHA256 }, size: PAYLOAD.length },
      { retries: 1 },
    );
    expect(created).toBe(false);
    expect(hits['/file'] ?? 0).toBe(before);
  });

  it('replaces an invalid existing file', async () => {
    const dest = join(tempRoot, 'stale.bin');
    await writeFile(dest, 'old data');
    const created = await downloadFile(
      { url: `${baseUrl}/file`, dest, hash: { algorithm: 'sha256', value: SHA256 }, size: PAYLOAD.length },
      { retries: 1 },
    );
    expect(created).toBe(true);
    expect(await readFile(dest)).toEqual(PAYLOAD);
  });

  it('fails with DownloadError on a hash mismatch and cleans up the .part file', async () => {
    const dir = join(tempRoot, 'hash-fail');
    const dest = join(dir, 'file.bin');
    await expect(
      downloadFile(
        { url: `${baseUrl}/bad-hash`, dest, hash: { algorithm: 'sha1', value: '0'.repeat(40) } },
        { retries: 1 },
      ),
    ).rejects.toBeInstanceOf(DownloadError);
    expect(await readdir(dir).catch(() => [])).toEqual([]);
  });

  it('fails on a size mismatch', async () => {
    const dir = join(tempRoot, 'size-fail');
    const dest = join(dir, 'short.bin');
    await expect(
      downloadFile({ url: `${baseUrl}/file`, dest, size: PAYLOAD.length + 10 }, { retries: 1 }),
    ).rejects.toBeInstanceOf(DownloadError);
    // The partial file must not be left behind.
    expect(await readdir(dir).catch(() => [])).toEqual([]);
  });

  it('fails with DownloadError on HTTP errors', async () => {
    await expect(
      downloadFile({ url: `${baseUrl}/missing`, dest: join(tempRoot, 'missing.bin') }, { retries: 1 }),
    ).rejects.toBeInstanceOf(DownloadError);
  });

  it('aborts promptly when the signal is cancelled', async () => {
    const controller = new AbortController();
    controller.abort();
    await expect(
      downloadFile({ url: `${baseUrl}/file`, dest: join(tempRoot, 'aborted.bin') }, { signal: controller.signal }),
    ).rejects.toThrow(/Aborted/);
  });
});

describe('runPool', () => {
  it('respects the concurrency limit and reports progress', async () => {
    let active = 0;
    let maxActive = 0;
    const done: number[] = [];
    const items = Array.from({ length: 12 }, (_, i) => i);
    await runPool(
      items,
      async (item) => {
        active += 1;
        maxActive = Math.max(maxActive, active);
        await new Promise((resolve) => setTimeout(resolve, item % 3 === 0 ? 8 : 2));
        active -= 1;
      },
      3,
      { onProgress: (completed) => done.push(completed) },
    );
    expect(maxActive).toBeLessThanOrEqual(3);
    expect(done).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  });

  it('stops scheduling new work after the first error', async () => {
    const started: number[] = [];
    await expect(
      runPool(
        [0, 1, 2, 3, 4, 5],
        async (item) => {
          started.push(item);
          if (item === 1) throw new Error('boom');
          await new Promise((resolve) => setTimeout(resolve, 5));
        },
        2,
      ),
    ).rejects.toThrow('boom');
    expect(started.length).toBeLessThan(6);
  });

  it('does nothing for an empty list', async () => {
    await expect(runPool([], async () => undefined, 4)).resolves.toBeUndefined();
  });
});

describe('downloadBatch', () => {
  it('downloads several files in parallel and reports byte progress', async () => {
    const tasks = Array.from({ length: 4 }, (_, i) => ({
      url: `${baseUrl}/batch/${i}`,
      dest: join(tempRoot, 'batch', `f${i}.txt`),
    }));
    const touched: string[] = [];
    await downloadBatch(tasks, 4, { onBytes: (task) => touched.push(task.url) });
    const files = await Promise.all(tasks.map((t) => readFile(t.dest, 'utf8')));
    expect(files).toHaveLength(4);
    files.forEach((body, i) => expect(body).toBe(`batch:/batch/${i}`));
    expect(new Set(touched).size).toBe(4);
  });
});
