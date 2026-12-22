import { join } from 'node:path';
import type {
  AssetDownload,
  AssetIndex,
  VersionJson,
  VersionManifest,
  VersionManifestEntry,
} from './types';
import { MOJANG_MANIFEST_URL, MOJANG_RESOURCES_URL } from './types';

export async function fetchJson<T>(url: string, fetchImpl: typeof fetch = fetch): Promise<T> {
  const response = await fetchImpl(url, {
    signal: AbortSignal.timeout(30_000),
    headers: { 'user-agent': 'AuraLauncher/0.1 (+https://example.invalid)' },
  });
  if (!response.ok) throw new Error(`Запрос ${url} завершился с HTTP ${response.status}`);
  return (await response.json()) as T;
}

export async function fetchVersionManifest(fetchImpl: typeof fetch = fetch): Promise<VersionManifest> {
  return fetchJson<VersionManifest>(MOJANG_MANIFEST_URL, fetchImpl);
}

export function mergeVersionJson(parent: VersionJson, child: VersionJson): VersionJson {
  return {
    ...parent,
    ...child,
    // The merged manifest is self-contained; keeping inheritsFrom would make resolveVersion loop.
    inheritsFrom: undefined,
    mainClass: child.mainClass ?? parent.mainClass,
    assetIndex: child.assetIndex ?? parent.assetIndex,
    assets: child.assets ?? parent.assets,
    javaVersion: child.javaVersion ?? parent.javaVersion,
    downloads: { ...parent.downloads, ...child.downloads },
    libraries: [...(child.libraries ?? []), ...(parent.libraries ?? [])],
    arguments: {
      game: [...(parent.arguments?.game ?? []), ...(child.arguments?.game ?? [])],
      jvm: [...(parent.arguments?.jvm ?? []), ...(child.arguments?.jvm ?? [])],
    },
    minecraftArguments: child.minecraftArguments ?? parent.minecraftArguments,
  };
}

export interface ResolveVersionOptions {
  fetchImpl?: typeof fetch;
  manifest?: VersionManifest;
}

/** Resolves a version (following `inheritsFrom`) into a single merged manifest. */
export async function resolveVersion(versionId: string, options: ResolveVersionOptions = {}): Promise<VersionJson> {
  const fetchImpl = options.fetchImpl ?? fetch;
  const manifest = options.manifest ?? (await fetchVersionManifest(fetchImpl));

  const load = async (id: string): Promise<VersionJson> => {
    const entry: VersionManifestEntry | undefined = manifest.versions.find((v) => v.id === id);
    if (!entry) throw new Error(`Версия ${id} не найдена в манифесте Mojang`);
    return fetchJson<VersionJson>(entry.url, fetchImpl);
  };

  let current = await load(versionId);
  const visited = new Set<string>([versionId]);
  // Walk the parent chain explicitly: mergeVersionJson drops inheritsFrom from the result.
  let parentId = current.inheritsFrom;

  while (parentId) {
    if (visited.has(parentId)) throw new Error(`Циклическое наследование версий: ${parentId}`);
    visited.add(parentId);
    const parent = await load(parentId);
    current = mergeVersionJson(parent, current);
    parentId = parent.inheritsFrom;
  }

  return current;
}

export async function fetchAssetIndex(
  version: VersionJson,
  fetchImpl: typeof fetch = fetch,
): Promise<AssetIndex> {
  if (!version.assetIndex) throw new Error(`В версии ${version.id} отсутствует assetIndex`);
  return fetchJson<AssetIndex>(version.assetIndex.url, fetchImpl);
}

/** Content-addressed asset objects under `<assetsDir>/objects/<first two hex chars>/<hash>`. */
export function buildAssetDownloads(index: AssetIndex, assetsDir: string): AssetDownload[] {
  const byHash = new Map<string, AssetDownload>();
  for (const object of Object.values(index.objects)) {
    if (byHash.has(object.hash)) continue;
    const prefix = object.hash.slice(0, 2);
    byHash.set(object.hash, {
      dest: join(assetsDir, 'objects', prefix, object.hash),
      url: `${MOJANG_RESOURCES_URL}/${prefix}/${object.hash}`,
      sha1: object.hash,
      size: object.size,
    });
  }
  return [...byHash.values()];
}

export function clientJarPath(versionsDir: string, versionName: string): string {
  return join(versionsDir, versionName, `${versionName}.jar`);
}
