import { describe, expect, it } from 'vitest';
import { join } from 'node:path';
import {
  buildAssetDownloads,
  clientJarPath,
  fetchJson,
  mergeVersionJson,
  resolveVersion,
  type VersionJson,
  type VersionManifest,
} from '../src/index';

const base: VersionJson = {
  id: 'child',
  type: 'release',
  mainClass: 'child.Main',
  libraries: [{ name: 'child:lib:1' }],
  arguments: { game: ['--child'], jvm: ['-child'] },
  downloads: { client: { path: 'p', url: 'https://x/client.jar', sha1: 'c', size: 10 } },
};

describe('mergeVersionJson', () => {
  it('inherits from the parent while child values win', () => {
    const parent: VersionJson = {
      id: 'parent',
      type: 'release',
      mainClass: 'parent.Main',
      assets: '5',
      assetIndex: { id: '5', sha1: 'a', size: 1, url: 'https://x/5.json' },
      javaVersion: { component: 'jre-legacy', majorVersion: 8 },
      libraries: [{ name: 'parent:lib:1' }],
      arguments: { game: ['--parent'], jvm: ['-parent'] },
      downloads: { client_mappings: { path: 'm', url: 'https://x/m.txt', sha1: 'm', size: 2 } },
    };

    const merged = mergeVersionJson(parent, { ...base, inheritsFrom: 'parent' });
    expect(merged.id).toBe('child');
    expect(merged.inheritsFrom).toBeUndefined();
    expect(merged.mainClass).toBe('child.Main');
    expect(merged.assets).toBe('5');
    expect(merged.assetIndex?.id).toBe('5');
    expect(merged.javaVersion).toEqual({ component: 'jre-legacy', majorVersion: 8 });
    expect(merged.downloads.client?.path).toBe('p');
    expect(merged.downloads.client_mappings?.path).toBe('m');
    // Child libraries come first and override duplicate coordinates in the launcher.
    expect(merged.libraries.map((l) => l.name)).toEqual(['child:lib:1', 'parent:lib:1']);
    expect(merged.arguments?.game).toEqual(['--parent', '--child']);
    expect(merged.arguments?.jvm).toEqual(['-parent', '-child']);
  });

  it('keeps parent mainClass and assetIndex when the child omits them', () => {
    const parent: VersionJson = {
      ...base,
      id: 'parent',
      mainClass: 'parent.Main',
      assetIndex: { id: '5', sha1: 'a', size: 1, url: 'https://x/5.json' },
    };
    const merged = mergeVersionJson(parent, { ...base, mainClass: undefined, assetIndex: undefined });
    expect(merged.mainClass).toBe('parent.Main');
    expect(merged.assetIndex?.id).toBe('5');
  });
});

describe('resolveVersion', () => {
  const manifest: VersionManifest = {
    latest: { release: 'child', snapshot: 'child' },
    versions: [
      { id: 'child', type: 'release', url: 'https://x/child.json', sha1: '', time: '', releaseTime: '' },
      { id: 'parent', type: 'release', url: 'https://x/parent.json', sha1: '', time: '', releaseTime: '' },
    ],
  };

  it('follows inheritsFrom and merges the chain', async () => {
    const parent: VersionJson = {
      id: 'parent',
      type: 'release',
      mainClass: 'parent.Main',
      libraries: [{ name: 'parent:lib:1' }],
    };
    const fetchImpl = (async (input: string | URL | Request) => {
      const url = String(input);
      const body = url.endsWith('child.json') ? { ...base, inheritsFrom: 'parent' } : parent;
      return new Response(JSON.stringify(body), { status: 200 });
    }) as typeof fetch;

    const merged = await resolveVersion('child', { manifest, fetchImpl });
    expect(merged.id).toBe('child');
    expect(merged.mainClass).toBe('child.Main');
    expect(merged.libraries.map((l) => l.name)).toEqual(['child:lib:1', 'parent:lib:1']);
  });

  it('rejects cycles and unknown versions', async () => {
    const cyclic: VersionManifest = {
      ...manifest,
      versions: [
        { ...manifest.versions[0]!, id: 'child', url: 'https://x/child.json' },
        { ...manifest.versions[1]!, id: 'parent', url: 'https://x/parent.json' },
      ],
    };
    const fetchImpl = (async (input: string | URL | Request) => {
      const url = String(input);
      const body = url.endsWith('child.json')
        ? { ...base, inheritsFrom: 'parent' }
        : { ...base, id: 'parent', inheritsFrom: 'child' };
      return new Response(JSON.stringify(body), { status: 200 });
    }) as typeof fetch;

    await expect(resolveVersion('child', { manifest: cyclic, fetchImpl })).rejects.toThrow(/Циклическое/);
    await expect(resolveVersion('missing', { manifest, fetchImpl })).rejects.toThrow(/не найдена/);
  });
});

describe('fetchJson', () => {
  it('throws on non-2xx responses', async () => {
    const fetchImpl = (async () => new Response('nope', { status: 404 })) as typeof fetch;
    await expect(fetchJson('https://x/a.json', fetchImpl)).rejects.toThrow(/HTTP 404/);
  });

  it('returns parsed JSON', async () => {
    const fetchImpl = (async () => new Response('{"ok":true}', { status: 200 })) as typeof fetch;
    await expect(fetchJson<{ ok: boolean }>('https://x/a.json', fetchImpl)).resolves.toEqual({ ok: true });
  });
});

describe('assets', () => {
  it('builds content-addressed asset downloads and deduplicates equal hashes', () => {
    const assetsDir = join('C:', 'assets');
    const result = buildAssetDownloads(
      {
        objects: {
          'icons/icon_16x16.png': { hash: 'aa11', size: 10 },
          'icons/icon_32x32.png': { hash: 'aa11', size: 10 },
          'minecraft/sounds.json': { hash: 'bb22', size: 20 },
        },
      },
      assetsDir,
    );
    expect(result).toHaveLength(2);
    expect(result[0]).toEqual({
      dest: join(assetsDir, 'objects', 'aa', 'aa11'),
      url: 'https://resources.download.minecraft.net/aa/aa11',
      sha1: 'aa11',
      size: 10,
    });
  });

  it('computes the client jar path', () => {
    expect(clientJarPath(join('C:', 'versions'), '1.21.11')).toBe(
      join('C:', 'versions', '1.21.11', '1.21.11.jar'),
    );
  });
});
