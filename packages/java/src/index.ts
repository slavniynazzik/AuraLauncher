import { execFile } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdir, readdir, rename, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import AdmZip from 'adm-zip';
import { downloadFile } from '@aura/downloader';

const execFileAsync = promisify(execFile);

const ADOPTIUM_API = 'https://api.adoptium.net/v3/assets/latest';

export interface EnsureJavaOptions {
  cacheDir: string;
  major?: number;
  signal?: AbortSignal;
  onBytes?: (received: number, total: number | null) => void;
  onStage?: (label: string) => void;
  /** User-provided Java executable; used instead of the managed runtime after validation. */
  javaPathOverride?: string;
  fetchImpl?: typeof fetch;
}

export interface JavaRuntime {
  javaPath: string;
  major: number;
  managed: boolean;
}

interface AdoptiumAsset {
  binary?: {
    package?: { link?: string; checksum?: string; name?: string; size?: number };
  };
  release_name?: string;
}

export async function detectJavaMajor(javaPath: string): Promise<number | null> {
  try {
    const { stdout, stderr } = await execFileAsync(javaPath, ['-version'], {
      windowsHide: true,
      timeout: 15_000,
    });
    const output = `${stdout}\n${stderr}`;
    const match = output.match(/version "(\d+)(?:\.(\d+))?/);
    if (!match) return null;
    const first = Number(match[1]);
    // Old style: 1.8.0_402 -> 8
    return first === 1 && match[2] ? Number(match[2]) : first;
  } catch {
    return null;
  }
}

export function managedJavaPath(cacheDir: string, major: number): string {
  const exe = process.platform === 'win32' ? 'java.exe' : 'java';
  return join(cacheDir, 'java', `temurin-${major}`, 'bin', exe);
}

function wait(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal?.reason ?? new Error('Aborted'));
    };
    signal?.addEventListener('abort', onAbort, { once: true });
  });
}

/** Adoptium's API occasionally drops connections; retry a few times before giving up. */
async function fetchAdoptiumJson(
  apiUrl: string,
  fetchImpl: typeof fetch,
  signal: AbortSignal | undefined,
  onRetry: (attempt: number) => void,
): Promise<AdoptiumAsset[]> {
  let lastError: unknown;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    if (signal?.aborted) throw signal.reason ?? new Error('Aborted');
    try {
      const response = await fetchImpl(apiUrl, { signal: signal ?? AbortSignal.timeout(30_000) });
      if (response.ok) return (await response.json()) as AdoptiumAsset[];
      if (response.status < 500 && response.status !== 429) {
        throw new Error(`Adoptium API вернул HTTP ${response.status}`);
      }
      lastError = new Error(`Adoptium API вернул HTTP ${response.status}`);
    } catch (error) {
      if (signal?.aborted) throw signal.reason ?? error;
      // A malformed request will not get better with retries.
      if (error instanceof Error && /HTTP \d+/.test(error.message) && !/HTTP (429|5\d\d)/.test(error.message)) throw error;
      lastError = error;
    }
    if (attempt < 3) {
      onRetry(attempt + 1);
      await wait(1500 * attempt, signal);
    }
  }
  const reason = lastError instanceof Error ? lastError.message : String(lastError);
  throw new Error(`Не удалось подключиться к Adoptium API (${reason})`);
}

async function findJavaExecutable(dir: string): Promise<string | null> {
  const exe = process.platform === 'win32' ? 'java.exe' : 'java';
  const entries = await readdir(dir, { withFileTypes: true }).catch(() => []);
  for (const entry of entries) {
    if (!entry.isDirectory()) continue;
    const candidate = join(dir, entry.name, 'bin', exe);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

/**
 * Returns a working Java runtime of the requested major version, downloading
 * Eclipse Temurin JRE into the shared cache when no managed copy exists.
 */
export async function ensureJava(options: EnsureJavaOptions): Promise<JavaRuntime> {
  const major = options.major ?? 21;
  const override = options.javaPathOverride?.trim();
  if (override) {
    const detected = await detectJavaMajor(override);
    if (detected !== major) {
      throw new Error(
        detected
          ? `Указанная Java ${detected} не подходит: для этой версии нужна Java ${major}.`
          : `Не удалось запустить Java по пути ${override}.`,
      );
    }
    return { javaPath: override, major, managed: false };
  }

  const root = join(options.cacheDir, 'java');
  const targetDir = join(root, `temurin-${major}`);
  const marker = join(targetDir, '.ready');
  const exe = process.platform === 'win32' ? 'java.exe' : 'java';
  const managedExe = join(targetDir, 'bin', exe);
  if (existsSync(marker) && existsSync(managedExe)) {
    return { javaPath: managedExe, major, managed: true };
  }

  const osName = process.platform === 'win32' ? 'windows' : process.platform === 'darwin' ? 'mac' : 'linux';
  const arch = process.arch === 'ia32' ? 'x32' : process.arch === 'arm64' ? 'aarch64' : 'x64';
  const apiUrl = `${ADOPTIUM_API}/${major}/hotspot?architecture=${arch}&image_type=jre&os=${osName}&vendor=eclipse`;

  options.onStage?.(`Поиск Java ${major}…`);
  const fetchImpl = options.fetchImpl ?? fetch;
  const assets = await fetchAdoptiumJson(apiUrl, fetchImpl, options.signal, (attempt) =>
    options.onStage?.(`Поиск Java ${major}… (попытка ${attempt})`),
  );
  const pkg = assets.find((a) => a.binary?.package?.link && a.binary.package.checksum)?.binary?.package;
  if (!pkg?.link || !pkg.checksum) throw new Error(`Не удалось найти сборку Temurin ${major} для ${osName}/${arch}`);

  await mkdir(root, { recursive: true });
  const archive = join(root, `temurin-${major}.zip`);
  options.onStage?.(`Загрузка Java ${major}…`);
  const downloadUrl = pkg.link.startsWith('http') ? pkg.link : `https://api.adoptium.net${pkg.link}`;
  await downloadFile(
    {
      url: downloadUrl,
      dest: archive,
      size: pkg.size,
      hash: { algorithm: 'sha256', value: pkg.checksum },
    },
    { signal: options.signal, onBytes: options.onBytes },
  );

  options.onStage?.(`Установка Java ${major}…`);
  const tmp = join(root, `tmp-${Date.now()}`);
  await rm(tmp, { recursive: true, force: true });
  await mkdir(tmp, { recursive: true });
  try {
    new AdmZip(archive).extractAllTo(tmp, true);
    const extractedExe = await findJavaExecutable(tmp);
    if (!extractedExe) throw new Error('В архиве Java не найден исполняемый файл');
    // extractedExe is an absolute path inside tmp (…/tmp-<ts>/<jdk-dir>/bin/java.exe);
    // take everything before "/bin/" as the JDK root.
    const extractedRoot = extractedExe.split(/[\\/]bin[\\/]/)[0]!;
    if (extractedRoot === extractedExe) throw new Error('Не удалось определить каталог установленной Java');
    await rm(targetDir, { recursive: true, force: true });
    await rename(extractedRoot, targetDir);
    await writeFile(marker, new Date().toISOString(), 'utf8');
  } finally {
    await rm(tmp, { recursive: true, force: true }).catch(() => undefined);
  }

  const detected = await detectJavaMajor(managedExe);
  if (detected !== major) throw new Error(`Установленная Java не запустилась (ожидалась версия ${major})`);
  return { javaPath: managedExe, major, managed: true };
}
