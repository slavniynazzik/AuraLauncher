import { createHash, randomBytes } from 'node:crypto';
import { createReadStream, createWriteStream } from 'node:fs';
import { mkdir, rename, rm, stat } from 'node:fs/promises';
import { dirname } from 'node:path';
import { Readable, Transform } from 'node:stream';
import { pipeline } from 'node:stream/promises';

export type HashAlgorithm = 'sha1' | 'sha256' | 'md5';

export interface FileHash {
  algorithm: HashAlgorithm;
  value: string;
}

export interface DownloadTask {
  url: string;
  dest: string;
  hash?: FileHash;
  size?: number;
}

export interface DownloadOptions {
  retries?: number;
  signal?: AbortSignal;
  /** Called with bytes downloaded so far and the known total (if any). */
  onBytes?: (received: number, total: number | null) => void;
  /** Overridable for tests. */
  fetchImpl?: typeof fetch;
}

export class DownloadError extends Error {
  constructor(
    message: string,
    public readonly url: string,
  ) {
    super(message);
    this.name = 'DownloadError';
  }
}

export async function hashFile(filePath: string, algorithm: HashAlgorithm = 'sha1'): Promise<string> {
  const hash = createHash(algorithm);
  await pipeline(createReadStream(filePath), hash);
  return hash.digest('hex');
}

export async function verifyFile(
  filePath: string,
  expected: FileHash,
  expectedSize?: number,
): Promise<boolean> {
  try {
    const info = await stat(filePath);
    if (!info.isFile()) return false;
    if (expectedSize !== undefined && info.size !== expectedSize) return false;
    if (info.size === 0 && expectedSize !== 0) return false;
    const actual = await hashFile(filePath, expected.algorithm);
    return actual.toLowerCase() === expected.value.toLowerCase();
  } catch {
    return false;
  }
}

function isAbort(error: unknown, signal?: AbortSignal): boolean {
  return Boolean(signal?.aborted) || (error instanceof Error && error.name === 'AbortError');
}

async function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  await new Promise<void>((resolve, reject) => {
    if (signal?.aborted) {
      reject(new Error('Aborted'));
      return;
    }
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(timer);
      reject(new Error('Aborted'));
    };
    signal?.addEventListener('abort', onAbort, { once: true });
  });
}

/**
 * Downloads a file with hash verification, retries and atomic replace.
 * Returns true when the file was downloaded, false when the existing file was already valid.
 */
export async function downloadFile(task: DownloadTask, options: DownloadOptions = {}): Promise<boolean> {
  const retries = options.retries ?? 3;
  const fetchImpl = options.fetchImpl ?? fetch;

  if (task.hash && (await verifyFile(task.dest, task.hash, task.size))) {
    options.onBytes?.(task.size ?? 0, task.size ?? null);
    return false;
  }

  await mkdir(dirname(task.dest), { recursive: true });

  let lastError: unknown;
  for (let attempt = 1; attempt <= retries; attempt += 1) {
    if (options.signal?.aborted) throw new Error('Aborted');
    const part = `${task.dest}.${randomBytes(4).toString('hex')}.part`;
    try {
      const timeout = AbortSignal.timeout(60_000);
      const signal = options.signal ? AbortSignal.any([options.signal, timeout]) : timeout;
      const response = await fetchImpl(task.url, { signal, redirect: 'follow' });
      if (!response.ok || !response.body) {
        throw new Error(`HTTP ${response.status} ${response.statusText}`.trim());
      }

      const total = task.size ?? Number(response.headers.get('content-length')) ?? null;
      const hash = task.hash ? createHash(task.hash.algorithm) : null;
      let received = 0;

      const counter = new Transform({
        transform(chunk: Buffer, _encoding, callback) {
          received += chunk.length;
          hash?.update(chunk);
          options.onBytes?.(received, Number.isFinite(total) ? total : null);
          callback(null, chunk);
        },
      });

      const body = Readable.fromWeb(response.body as Parameters<typeof Readable.fromWeb>[0]);
      await pipeline(body, counter, createWriteStream(part), { signal: options.signal });

      if (task.hash) {
        const actual = hash!.digest('hex').toLowerCase();
        if (actual !== task.hash.value.toLowerCase()) {
          throw new Error(`Хеш не совпадает: ожидался ${task.hash.value}, получен ${actual}`);
        }
      }
      if (task.size !== undefined && received !== task.size) {
        throw new Error(`Неверный размер файла: ожидался ${task.size}, получен ${received}`);
      }

      // Windows может временно блокировать файл (антивирус, индексатор) — пробуем ещё раз.
      for (let i = 0; ; i += 1) {
        try {
          await rename(part, task.dest);
          break;
        } catch (error) {
          if (i >= 5) throw error;
          await sleep(120 * (i + 1), options.signal);
        }
      }
      return true;
    } catch (error) {
      await rm(part, { force: true }).catch(() => undefined);
      if (isAbort(error, options.signal)) throw new Error('Aborted');
      lastError = error;
      if (attempt < retries) await sleep(400 * attempt, options.signal);
    }
  }

  const reason = lastError instanceof Error ? lastError.message : String(lastError);
  throw new DownloadError(`Не удалось скачать ${task.url}: ${reason}`, task.url);
}

export interface PoolOptions {
  signal?: AbortSignal;
  /** Called after each completed task with the number of completed tasks. */
  onProgress?: (completed: number, total: number) => void;
}

/** Runs `worker` over `items` with bounded concurrency. Stops scheduling new work on abort. */
export async function runPool<T>(
  items: readonly T[],
  worker: (item: T, index: number) => Promise<void>,
  concurrency: number,
  options: PoolOptions = {},
): Promise<void> {
  let next = 0;
  let completed = 0;
  let firstError: unknown = null;

  const runners = Array.from({ length: Math.max(1, Math.min(concurrency, items.length)) }, async () => {
    for (;;) {
      if (firstError) return;
      if (options.signal?.aborted) {
        firstError = new Error('Aborted');
        return;
      }
      const index = next;
      next += 1;
      if (index >= items.length) return;
      try {
        await worker(items[index], index);
        completed += 1;
        options.onProgress?.(completed, items.length);
      } catch (error) {
        if (!firstError) firstError = error;
        return;
      }
    }
  });

  await Promise.all(runners);
  if (firstError) throw firstError;
}

/** Downloads a list of tasks with bounded concurrency and reports file-level progress. */
export async function downloadBatch(
  tasks: readonly DownloadTask[],
  concurrency = 8,
  options: PoolOptions & { onBytes?: (task: DownloadTask, received: number, total: number | null) => void } = {},
): Promise<void> {
  await runPool(
    tasks,
    async (task) => {
      await downloadFile(task, {
        signal: options.signal,
        onBytes: options.onBytes ? (received, total) => options.onBytes!(task, received, total) : undefined,
      });
    },
    concurrency,
    options,
  );
}
