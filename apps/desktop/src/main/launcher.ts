import { spawn, type ChildProcess } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import { release as osRelease } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { createInterface } from 'node:readline';
import type { Readable } from 'node:stream';
import {
  APP_NAME,
  IDLE_LAUNCH_STATE,
  type BackendApi,
  type LaunchState,
  type LogLine,
  type Session,
  type Settings,
} from '@aura/shared';
import {
  buildAssetDownloads,
  buildLaunchArguments,
  clientJarPath,
  extractNatives,
  fetchAssetIndex,
  platformOs,
  resolveLibraries,
  resolveVersion,
} from '@aura/minecraft-core';
import { downloadBatch, type DownloadTask } from '@aura/downloader';
import { ensureJava } from '@aura/java';
import { buildAuthlibJvmArgs, ensureAuthlibInjector } from '@aura/authlib';
import type { AppPaths } from './paths';

const MAX_LOGS = 600;
/** Sessions shorter than this are not counted as playtime (crashes during startup). */
const MIN_PLAY_SECONDS = 10;

export interface LauncherDeps {
  paths: AppPaths;
  appVersion: string;
  getSettings(): Settings;
  getBackend(): BackendApi;
  getSession(): Session | null;
  setSession(session: Session | null): Promise<void>;
  emitState(state: LaunchState): void;
  emitLog(line: LogLine): void;
  addPlaytime(seconds: number): Promise<void>;
  onRunning(): void;
}

function resolveInside(root: string, relative: string): string {
  const target = resolve(root, relative);
  const rootResolved = resolve(root);
  if (target !== rootResolved && !target.startsWith(rootResolved + sep)) {
    throw new Error(`Подозрительный путь в манифесте клиента: ${relative}`);
  }
  return target;
}

/** Node's fetch reports network failures as a bare "fetch failed"; make it readable. */
export function describeLaunchError(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error);
  if (/^fetch failed$/i.test(message.trim())) {
    const code = (error as { cause?: { code?: string } })?.cause?.code;
    return `Нет соединения с сервером загрузки${code ? ` (${code})` : ''}. Проверьте интернет и повторите запуск.`;
  }
  return message;
}

function abortError(): Error {
  const error = new Error('Aborted');
  error.name = 'AbortError';
  return error;
}

/**
 * Owns the whole launch pipeline: session refresh, version resolution, Java,
 * downloads, native extraction, authlib-injector and the game process lifecycle.
 */
export class LauncherService {
  private state: LaunchState = { ...IDLE_LAUNCH_STATE };
  private logs: LogLine[] = [];
  private child: ChildProcess | null = null;
  private abort: AbortController | null = null;
  private stopRequested = false;
  private runningSince: number | null = null;

  constructor(private readonly deps: LauncherDeps) {}

  getState(): LaunchState {
    return this.state;
  }

  getLogs(): LogLine[] {
    return this.logs;
  }

  private update(patch: Partial<LaunchState>): void {
    this.state = { ...this.state, ...patch };
    this.deps.emitState(this.state);
  }

  private log(stream: LogLine['stream'], line: string): void {
    if (!line.trim()) return;
    const entry: LogLine = { ts: Date.now(), stream, line: line.slice(0, 2000) };
    this.logs.push(entry);
    if (this.logs.length > MAX_LOGS) this.logs.splice(0, this.logs.length - MAX_LOGS);
    this.deps.emitLog(entry);
  }

  private throwIfStopped(signal: AbortSignal): void {
    if (signal.aborted || this.stopRequested) throw abortError();
  }

  async play(): Promise<void> {
    if (this.state.status !== 'idle' && this.state.status !== 'error') {
      throw new Error('Игра уже запускается или запущена');
    }
    void this.run();
  }

  async stop(): Promise<void> {
    if (this.state.status === 'idle' || this.state.status === 'error') return;
    this.stopRequested = true;
    this.update({ status: 'stopping', message: 'Остановка…', progress: null });
    this.abort?.abort();
    const child = this.child;
    if (child) {
      try {
        child.kill();
      } catch {
        // already dead
      }
      // Windows: make sure the JVM tree does not survive a stubborn exit.
      const timer = setTimeout(() => {
        if (this.child === child && child.pid) {
          try {
            spawn('taskkill', ['/pid', String(child.pid), '/T', '/F'], { windowsHide: true });
          } catch {
            // ignore
          }
        }
      }, 4000);
      timer.unref?.();
    }
  }

  private finishStopped(message = 'Запуск отменён'): void {
    this.child = null;
    this.runningSince = null;
    this.stopRequested = false;
    this.update({
      status: 'idle',
      message,
      progress: null,
      error: null,
      startedAt: null,
      runningSince: null,
      address: null,
    });
  }

  private async run(): Promise<void> {
    this.stopRequested = false;
    this.logs = [];
    const abort = new AbortController();
    this.abort = abort;
    const { signal } = abort;

    try {
      const { paths } = this.deps;
      const settings = this.deps.getSettings();
      const backend = this.deps.getBackend();
      const session = this.deps.getSession();
      if (!session) throw new Error('Войдите в аккаунт, чтобы начать игру');

      this.update({
        status: 'preparing',
        message: 'Подготовка к запуску…',
        error: null,
        progress: null,
        startedAt: Date.now(),
        runningSince: null,
        address: null,
      });
      this.log('system', 'Подготовка к запуску…');

      // 1. Keep the session fresh before touching the network-heavy part.
      let active = session;
      if (active.expiresAt - Date.now() < 120_000) {
        this.update({ message: 'Обновление сессии…' });
        try {
          active = await backend.refresh(active.refreshToken);
          await this.deps.setSession(active);
        } catch {
          await this.deps.setSession(null);
          throw new Error('Сессия истекла — войдите в аккаунт заново');
        }
      }
      this.throwIfStopped(signal);

      // 2. Backend data: launcher config, client manifest, server address.
      this.update({ message: 'Получение данных сервера…' });
      const [config, manifest, serverInfo] = await Promise.all([
        backend.getLauncherConfig(),
        backend.getClientManifest(active.accessToken),
        backend.getServer(),
      ]);
      const versionId = config.version || serverInfo.version;
      const javaMajor = config.javaMajor || 21;
      this.throwIfStopped(signal);

      // 3. Java runtime (auto-downloaded once).
      this.update({ message: `Проверка Java ${javaMajor}…` });
      const java = await ensureJava({
        cacheDir: paths.cacheDir,
        major: javaMajor,
        javaPathOverride: settings.javaPath || undefined,
        signal,
        onStage: (label) => {
          if (!signal.aborted) this.update({ message: label });
        },
        onBytes: (received, total) => {
          if (signal.aborted) return;
          this.update({
            status: 'downloading',
            progress: { label: `Загрузка Java ${javaMajor}`, current: received, total: total ?? 0 },
          });
        },
      });
      this.throwIfStopped(signal);
      this.log('system', `Java: ${java.javaPath} (${java.major})`);

      // 4. Mojang version manifest, libraries, assets.
      this.update({ status: 'preparing', message: `Получение данных версии ${versionId}…`, progress: null });
      const version = await resolveVersion(versionId);
      this.throwIfStopped(signal);

      const libraries = resolveLibraries(version.libraries, {
        librariesDir: paths.librariesDir,
        ctx: { os: platformOs(), osVersion: osRelease(), arch: process.arch, features: {} },
      });

      this.update({ message: 'Загрузка списка ресурсов…' });
      const assetIndex = await fetchAssetIndex(version);
      this.throwIfStopped(signal);

      const tasks: DownloadTask[] = [];

      for (const lib of libraries.downloads) {
        tasks.push({
          url: lib.url,
          dest: lib.dest,
          size: lib.sha1 ? lib.size : undefined,
          hash: lib.sha1 ? { algorithm: 'sha1', value: lib.sha1 } : undefined,
        });
      }

      const client = version.downloads?.client;
      if (!client) throw new Error(`В версии ${version.id} отсутствует клиентский jar`);
      tasks.push({
        url: client.url,
        dest: clientJarPath(paths.versionsDir, version.id),
        size: client.size,
        hash: { algorithm: 'sha1', value: client.sha1 },
      });

      if (version.assetIndex) {
        tasks.push({
          url: version.assetIndex.url,
          dest: join(paths.assetsDir, 'indexes', `${version.assetIndex.id}.json`),
          size: version.assetIndex.size,
          hash: { algorithm: 'sha1', value: version.assetIndex.sha1 },
        });
      }

      for (const asset of buildAssetDownloads(assetIndex, paths.assetsDir)) {
        tasks.push({
          url: asset.url,
          dest: asset.dest,
          size: asset.size,
          hash: { algorithm: 'sha1', value: asset.sha1 },
        });
      }

      // 5. Files delivered by our own backend (client pack / modpack update).
      for (const file of manifest.files) {
        tasks.push({
          url: file.url,
          dest: resolveInside(paths.instanceDir, file.path),
          size: file.size,
          hash: { algorithm: 'sha1', value: file.sha1 },
        });
      }

      await mkdir(paths.instanceDir, { recursive: true });
      await mkdir(paths.nativesDir, { recursive: true });

      if (tasks.length > 0) {
        this.update({
          status: 'downloading',
          message: `Проверка и загрузка файлов (${tasks.length})…`,
          progress: { label: 'Файлы игры', current: 0, total: tasks.length },
        });
        this.log('system', `Файлов к проверке: ${tasks.length}`);
        await downloadBatch(tasks, 8, {
          signal,
          onProgress: (completed, total) => {
            if (signal.aborted) return;
            this.update({
              status: 'downloading',
              message: `Проверка и загрузка файлов (${completed}/${total})…`,
              progress: { label: 'Файлы игры', current: completed, total },
            });
          },
        });
      }
      this.throwIfStopped(signal);

      // 6. Legacy native libraries (pre-1.19 versions); modern versions carry natives on the classpath.
      if (libraries.nativeJars.length > 0) {
        this.update({ message: 'Распаковка библиотек…', progress: null });
        for (const native of libraries.nativeJars) {
          await extractNatives(native.jarPath, paths.nativesDir, native.exclude);
        }
      }
      this.throwIfStopped(signal);

      // 7. authlib-injector is only used with a real Yggdrasil backend.
      const extraJvmArgs: string[] = [];
      if (active.yggdrasilRoot) {
        this.update({ status: 'downloading', message: 'Проверка authlib-injector…', progress: null });
        const jarPath = await ensureAuthlibInjector({
          cacheDir: paths.cacheDir,
          signal,
          onBytes: (received, total) => {
            if (signal.aborted) return;
            this.update({
              status: 'downloading',
              progress: { label: 'authlib-injector', current: received, total: total ?? 0 },
            });
          },
        });
        extraJvmArgs.push(...buildAuthlibJvmArgs(jarPath, active.yggdrasilRoot));
        this.log('system', 'authlib-injector подключён');
      }
      this.throwIfStopped(signal);

      // 8. Build arguments and spawn.
      const built = buildLaunchArguments({
        version,
        versionName: version.id,
        gameDir: paths.instanceDir,
        assetsDir: paths.assetsDir,
        librariesDir: paths.librariesDir,
        nativesDir: paths.nativesDir,
        versionsDir: paths.versionsDir,
        libraryClasspath: libraries.classpath,
        memoryMb: settings.memoryMb,
        launcherName: APP_NAME,
        launcherVersion: this.deps.appVersion,
        auth: {
          playerName: active.profile.name,
          uuid: active.profile.uuid,
          accessToken: active.accessToken,
          userType: active.yggdrasilRoot ? 'mojang' : 'msa',
        },
        server: { host: serverInfo.host, port: serverInfo.port },
        extraJvmArgs,
      });

      this.update({ status: 'launching', message: 'Запуск Minecraft…', progress: null });
      this.log('system', `Запуск: ${java.javaPath} (${version.id}, ${settings.memoryMb} МБ)`);

      const child = spawn(java.javaPath, built.allArgs, {
        cwd: paths.instanceDir,
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
      });
      this.child = child;

      let spawned = false;
      this.attachReader(child.stdout, 'stdout');
      this.attachReader(child.stderr, 'stderr');

      child.once('spawn', () => {
        spawned = true;
        this.runningSince = Date.now();
        const address = `${serverInfo.host}:${serverInfo.port}`;
        this.update({
          status: 'running',
          message: 'Игра запущена',
          progress: null,
          error: null,
          runningSince: this.runningSince,
          address,
        });
        this.log('system', `Игра запущена. Сервер: ${address}`);
        this.deps.onRunning();
      });

      child.once('error', (error) => {
        this.log('system', `Не удалось запустить процесс: ${error.message}`);
        if (!spawned && this.child === child) {
          this.child = null;
          if (this.stopRequested) this.finishStopped();
          else {
            this.update({
              status: 'error',
              message: 'Не удалось запустить игру',
              error: `Не удалось запустить Java: ${error.message}`,
              progress: null,
              startedAt: null,
              runningSince: null,
            });
          }
        }
      });

      child.once('exit', (code) => {
        if (this.child !== child) return;
        void this.handleExit(code);
      });
    } catch (error) {
      if (this.stopRequested || (error instanceof Error && error.name === 'AbortError')) {
        this.finishStopped();
        return;
      }
      const message = describeLaunchError(error);
      this.log('system', `Ошибка запуска: ${message}`);
      this.child = null;
      this.runningSince = null;
      this.update({
        status: 'error',
        message: 'Не удалось запустить игру',
        error: message,
        progress: null,
        startedAt: null,
        runningSince: null,
        address: null,
      });
    } finally {
      if (this.abort === abort) this.abort = null;
    }
  }

  private attachReader(stream: Readable | null, kind: 'stdout' | 'stderr'): void {
    if (!stream) return;
    const rl = createInterface({ input: stream, crlfDelay: Infinity });
    rl.on('line', (line) => this.log(kind, line));
  }

  private async handleExit(code: number | null): Promise<void> {
    const seconds = this.runningSince ? (Date.now() - this.runningSince) / 1000 : 0;
    const wasStopping = this.stopRequested;
    this.child = null;
    this.runningSince = null;
    this.stopRequested = false;

    if (seconds >= MIN_PLAY_SECONDS) {
      await this.deps.addPlaytime(seconds).catch((error) => {
        this.log('system', `Не удалось сохранить статистику: ${String(error)}`);
      });
    }

    if (wasStopping) {
      this.update({ status: 'idle', message: 'Игра остановлена', progress: null, error: null, startedAt: null, runningSince: null, address: null });
      return;
    }
    if (code === 0) {
      this.update({ status: 'idle', message: 'Игра завершена', progress: null, error: null, startedAt: null, runningSince: null, address: null });
      return;
    }
    this.log('system', `Процесс Minecraft завершился с кодом ${code ?? 'null'}`);
    this.update({
      status: 'error',
      message: 'Игра завершилась с ошибкой',
      error: `Процесс завершился с кодом ${code ?? 'неизвестно'}. Подробности — в логе запуска.`,
      progress: null,
      startedAt: null,
      runningSince: null,
      address: null,
    });
  }
}
