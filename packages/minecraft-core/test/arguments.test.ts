import { describe, expect, it } from 'vitest';
import { join } from 'node:path';
import {
  buildLaunchArguments,
  supportsQuickPlay,
  type LaunchOptions,
  type VersionJson,
} from '../src/index';

const VERSION: VersionJson = {
  id: '1.21.11',
  type: 'release',
  mainClass: 'net.minecraft.client.main.Main',
  assets: '29',
  assetIndex: { id: '29', sha1: 'x', size: 1, totalSize: 1, url: 'https://x/index.json' },
  libraries: [],
  arguments: {
    jvm: [
      '-Djava.library.path=${natives_directory}',
      '-Dminecraft.launcher.brand=${launcher_name}',
      '-Dminecraft.launcher.version=${launcher_version}',
      '-cp',
      '${classpath}',
      {
        rules: [{ action: 'allow', features: { has_custom_resolution: true } }],
        value: ['--width', '${resolution_width}', '--height', '${resolution_height}'],
      },
      { rules: [{ action: 'allow', os: { name: 'osx' } }], value: '-XstartOnFirstThread' },
    ],
    game: [
      '--username',
      '${auth_player_name}',
      '--version',
      '${version_name}',
      '--uuid',
      '${auth_uuid}',
      '--accessToken',
      '${auth_access_token}',
      '--userType',
      '${user_type}',
      '--assetIndex',
      '${assets_index_name}',
      { rules: [{ action: 'allow', features: { is_quick_play_multiplayer: true } }], value: ['--quickPlayMultiplayer', '${quickPlayMultiplayer}'] },
      '--quickPlayPath',
      '${quickPlayPath}',
      { rules: [{ action: 'allow', features: { is_quick_play_multiplayer: false } }], value: ['--demo', '${unknown_placeholder}'] },
    ],
  },
};

function makeOptions(overrides: Partial<LaunchOptions> = {}): LaunchOptions {
  return {
    version: VERSION,
    versionName: '1.21.11',
    gameDir: join('C:', 'game'),
    assetsDir: join('C:', 'assets'),
    librariesDir: join('C:', 'libraries'),
    nativesDir: join('C:', 'natives'),
    versionsDir: join('C:', 'versions'),
    libraryClasspath: [join('C:', 'libraries', 'a.jar'), join('C:', 'libraries', 'b.jar')],
    memoryMb: 4096,
    launcherName: 'AuraLauncher',
    launcherVersion: '0.1.0',
    auth: { playerName: 'Steve', uuid: '12345678-1234-4234-a234-123456789abc', accessToken: 'tok', userType: 'msa' },
    server: { host: 'play.aura-craft.example', port: 25565 },
    platform: { os: 'windows', osVersion: '10.0', arch: 'x64', pathSeparator: ';' },
    ...overrides,
  };
}

function valueAfter(args: string[], flag: string): string | undefined {
  const i = args.indexOf(flag);
  return i >= 0 ? args[i + 1] : undefined;
}

describe('buildLaunchArguments', () => {
  it('detects quick play support', () => {
    expect(supportsQuickPlay(VERSION)).toBe(true);
    expect(supportsQuickPlay({ ...VERSION, arguments: { game: ['--username', '${auth_player_name}'] } })).toBe(false);
    expect(supportsQuickPlay({ ...VERSION, arguments: undefined, minecraftArguments: '--username ${auth_player_name}' })).toBe(false);
  });

  it('builds memory, auth and quick-play arguments for 1.21.11', () => {
    const built = buildLaunchArguments(makeOptions());
    expect(built.mainClass).toBe('net.minecraft.client.main.Main');
    expect(built.javaArgs.slice(0, 2)).toEqual(['-Xms512M', '-Xmx4096M']);
    expect(built.javaArgs).toContain('-Djava.library.path=' + join('C:', 'natives'));
    expect(built.javaArgs).toContain('-Dminecraft.launcher.brand=AuraLauncher');
    expect(built.javaArgs).not.toContain('-XstartOnFirstThread');
    expect(built.javaArgs).not.toContain('--width');

    expect(valueAfter(built.gameArgs, '--username')).toBe('Steve');
    expect(valueAfter(built.gameArgs, '--uuid')).toBe('1234567812344234a234123456789abc');
    expect(valueAfter(built.gameArgs, '--accessToken')).toBe('tok');
    expect(valueAfter(built.gameArgs, '--userType')).toBe('msa');
    expect(valueAfter(built.gameArgs, '--assetIndex')).toBe('29');
    expect(valueAfter(built.gameArgs, '--quickPlayMultiplayer')).toBe('play.aura-craft.example:25565');
    // quickPlayPath is stripped when quick play is used, and the "no quick play" rules arg stays out.
    expect(built.gameArgs).not.toContain('--quickPlayPath');
    expect(built.gameArgs).not.toContain('--demo');
    // Classic --server/--port pair is not emitted when quick play is active.
    expect(built.gameArgs).not.toContain('--server');

    expect(built.allArgs.slice(0, built.jvmArgCount)).toEqual(built.javaArgs);
    expect(built.allArgs[built.jvmArgCount]).toBe('net.minecraft.client.main.Main');
    expect(built.classpath).toEqual([
      join('C:', 'libraries', 'a.jar'),
      join('C:', 'libraries', 'b.jar'),
      join('C:', 'versions', '1.21.11', '1.21.11.jar'),
    ]);
  });

  it('adds feature-dependent args and keeps the classpath separator', () => {
    const built = buildLaunchArguments(
      makeOptions({
        resolution: { width: 1280, height: 720 },
        platform: { os: 'linux', osVersion: '', arch: 'x64', pathSeparator: ':' },
      }),
    );
    expect(valueAfter(built.javaArgs, '--width')).toBe('1280');
    expect(valueAfter(built.javaArgs, '--height')).toBe('720');
    expect(valueAfter(built.javaArgs, '-cp')).toBe(built.classpath.join(':'));
  });

  it('leaves quick play out when the server is missing', () => {
    const built = buildLaunchArguments(makeOptions({ server: undefined }));
    expect(built.gameArgs).not.toContain('--quickPlayMultiplayer');
    expect(built.gameArgs).not.toContain('--server');
    expect(built.gameArgs).not.toContain('--port');
  });

  it('falls back to --server/--port for versions without quick play', () => {
    const legacy: VersionJson = {
      ...VERSION,
      arguments: {
        jvm: ['-cp', '${classpath}'],
        game: ['--username', '${auth_player_name}', '--version', '${version_name}'],
      },
    };
    const built = buildLaunchArguments(makeOptions({ version: legacy }));
    expect(valueAfter(built.gameArgs, '--server')).toBe('play.aura-craft.example');
    expect(valueAfter(built.gameArgs, '--port')).toBe('25565');
  });

  it('supports very old versions that only have minecraftArguments', () => {
    const old: VersionJson = {
      id: '1.8.9',
      type: 'release',
      mainClass: 'net.minecraft.client.main.Main',
      libraries: [],
      minecraftArguments:
        '--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties}',
    };
    const built = buildLaunchArguments(makeOptions({ version: old, versionName: '1.8.9' }));
    expect(built.javaArgs.slice(0, 3)).toEqual([
      '-Xms512M',
      '-Xmx4096M',
      '-Djava.library.path=' + join('C:', 'natives'),
    ]);
    expect(valueAfter(built.javaArgs, '-cp')).toBe(built.classpath.join(';'));
    expect(valueAfter(built.gameArgs, '--username')).toBe('Steve');
    expect(valueAfter(built.gameArgs, '--gameDir')).toBe(join('C:', 'game'));
    expect(valueAfter(built.gameArgs, '--server')).toBe('play.aura-craft.example');
    expect(valueAfter(built.gameArgs, '--port')).toBe('25565');
  });

  it('puts extra JVM args (authlib-injector) between memory and game JVM args', () => {
    const built = buildLaunchArguments(makeOptions({ extraJvmArgs: ['-javaagent:authlib.jar=ely.by'] }));
    expect(built.javaArgs[2]).toBe('-javaagent:authlib.jar=ely.by');
    expect(built.javaArgs.indexOf('-cp')).toBeGreaterThan(2);
  });

  it('uses custom user type and launcher version placeholders', () => {
    const built = buildLaunchArguments(
      makeOptions({ auth: { ...makeOptions().auth, userType: 'mojang' }, launcherVersion: '9.9.9' }),
    );
    expect(valueAfter(built.gameArgs, '--userType')).toBe('mojang');
    expect(built.javaArgs).toContain('-Dminecraft.launcher.version=9.9.9');
  });

  it('throws when mainClass is missing', () => {
    expect(() => buildLaunchArguments(makeOptions({ version: { ...VERSION, mainClass: undefined } }))).toThrow();
  });
});
