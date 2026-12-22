import { describe, expect, it } from 'vitest';
import { join } from 'node:path';
import {
  mavenToPath,
  resolveLibraries,
  rulesAllow,
  type Library,
  type RuleContext,
} from '../src/index';

const winCtx: RuleContext = {
  os: 'windows',
  osVersion: '10.0',
  arch: 'x64',
  features: {},
};

describe('rulesAllow', () => {
  it('allows when there are no rules', () => {
    expect(rulesAllow(undefined, winCtx)).toBe(true);
    expect(rulesAllow([], winCtx)).toBe(true);
  });

  it('allows only matching os (allow-list)', () => {
    const rules = [{ action: 'allow' as const, os: { name: 'osx' } }];
    expect(rulesAllow(rules, winCtx)).toBe(false);
    expect(rulesAllow(rules, { ...winCtx, os: 'osx' })).toBe(true);
  });

  it('uses last matching rule (disallow wins for windows)', () => {
    const rules = [
      { action: 'allow' as const },
      { action: 'disallow' as const, os: { name: 'windows' } },
    ];
    expect(rulesAllow(rules, winCtx)).toBe(false);
    expect(rulesAllow(rules, { ...winCtx, os: 'linux' })).toBe(true);
  });

  it('checks os version as a regex', () => {
    const rules = [
      { action: 'allow' as const, os: { name: 'windows', version: '^10\\.' } },
      { action: 'disallow' as const, os: { name: 'windows', version: '^6\\.' } },
    ];
    expect(rulesAllow(rules, winCtx)).toBe(true);
    expect(rulesAllow(rules, { ...winCtx, osVersion: '6.1' })).toBe(false);
  });

  it('checks features strictly against the context', () => {
    const rules = [{ action: 'allow' as const, features: { is_quick_play_multiplayer: true } }];
    expect(rulesAllow(rules, winCtx)).toBe(false);
    expect(rulesAllow(rules, { ...winCtx, features: { is_quick_play_multiplayer: true } })).toBe(true);
    const negative = [{ action: 'allow' as const, features: { has_custom_resolution: false } }];
    expect(rulesAllow(negative, winCtx)).toBe(true);
  });

  it('matches architecture rules', () => {
    const rules = [
      { action: 'allow' as const },
      { action: 'disallow' as const, os: { arch: 'x86' } },
    ];
    expect(rulesAllow(rules, winCtx)).toBe(true);
    expect(rulesAllow(rules, { ...winCtx, arch: 'ia32' })).toBe(false);
  });
});

describe('mavenToPath', () => {
  it('converts coordinates to a repository path', () => {
    expect(mavenToPath('org.lwjgl:lwjgl:3.3.3')).toBe('org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar');
    expect(mavenToPath('org.lwjgl:lwjgl:3.3.3:natives-windows')).toBe(
      'org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar',
    );
  });

  it('rejects malformed coordinates', () => {
    expect(() => mavenToPath('org.lwjgl:lwjgl')).toThrow();
  });
});

describe('resolveLibraries', () => {
  const librariesDir = join('C:', 'cache', 'libraries');

  it('collects modern artifacts on the classpath and deduplicates downloads', () => {
    const libs: Library[] = [
      {
        name: 'com.example:alpha:1.0',
        downloads: {
          artifact: { path: 'com/example/alpha/1.0/alpha-1.0.jar', url: 'https://x/a.jar', sha1: 'a', size: 1 },
        },
      },
      {
        name: 'com.example:alpha:1.0',
        downloads: {
          artifact: { path: 'com/example/alpha/1.0/alpha-1.0.jar', url: 'https://x/a.jar', sha1: 'a', size: 1 },
        },
      },
      {
        name: 'com.example:mac-only:1.0',
        rules: [{ action: 'allow', os: { name: 'osx' } }],
        downloads: {
          artifact: { path: 'com/example/mac-only/1.0/mac-only-1.0.jar', url: 'https://x/m.jar', sha1: 'b', size: 1 },
        },
      },
    ];

    const result = resolveLibraries(libs, { librariesDir, ctx: winCtx });
    const alpha = join(librariesDir, 'com/example/alpha/1.0/alpha-1.0.jar');
    expect(result.classpath).toEqual([alpha, alpha]);
    expect(result.downloads.map((d) => d.path)).toEqual(['com/example/alpha/1.0/alpha-1.0.jar']);
    expect(result.downloads[0]?.dest).toBe(alpha);
    expect(result.nativeJars).toEqual([]);
  });

  it('returns native jars separately for legacy natives maps', () => {
    const libs: Library[] = [
      {
        name: 'com.example:native:1.0',
        natives: { windows: 'natives-windows-${arch}' },
        extract: { exclude: ['META-INF/'] },
        downloads: {
          artifact: { path: 'com/example/native/1.0/native-1.0.jar', url: 'https://x/n.jar', sha1: 'a', size: 1 },
          classifiers: {
            'natives-windows-64': {
              path: 'com/example/native/1.0/native-1.0-natives-windows-64.jar',
              url: 'https://x/n64.jar',
              sha1: 'b',
              size: 2,
            },
          },
        },
      },
    ];

    const result = resolveLibraries(libs, { librariesDir, ctx: winCtx });
    expect(result.classpath).toHaveLength(1);
    expect(result.downloads).toHaveLength(2);
    expect(result.nativeJars).toEqual([
      {
        jarPath: join(librariesDir, 'com/example/native/1.0/native-1.0-natives-windows-64.jar'),
        exclude: ['META-INF/'],
      },
    ]);
  });

  it('falls back to maven coordinates when no artifact download is listed', () => {
    const libs: Library[] = [{ name: 'net.example:mod:2.0', url: 'https://maven.example/' }];
    const result = resolveLibraries(libs, { librariesDir, ctx: winCtx });
    expect(result.downloads).toHaveLength(1);
    expect(result.downloads[0]).toMatchObject({
      path: 'net/example/mod/2.0/mod-2.0.jar',
      url: 'https://maven.example/net/example/mod/2.0/mod-2.0.jar',
      sha1: '',
    });
  });
});
