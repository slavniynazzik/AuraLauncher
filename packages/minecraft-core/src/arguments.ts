import { join } from 'node:path';
import type { BuiltLaunch, LaunchOptions, RuleArg, VersionJson } from './types';
import { platformOs, rulesAllow } from './rules';
import type { RuleContext } from './types';
import { clientJarPath } from './version';

function expandArgs(entries: Array<string | RuleArg>, ctx: RuleContext): string[] {
  const out: string[] = [];
  for (const entry of entries) {
    if (typeof entry === 'string') {
      out.push(entry);
      continue;
    }
    if (!rulesAllow(entry.rules, ctx)) continue;
    if (Array.isArray(entry.value)) out.push(...entry.value);
    else out.push(entry.value);
  }
  return out;
}

export function supportsQuickPlay(version: VersionJson): boolean {
  return JSON.stringify(version.arguments?.game ?? []).includes('quickPlayMultiplayer');
}

function replacePlaceholders(input: string, values: Record<string, string>): string {
  return input.replace(/\$\{([^}]+)\}/g, (_match, key: string) => values[key] ?? '');
}

export function buildLaunchArguments(options: LaunchOptions): BuiltLaunch {
  const { version } = options;
  if (!version.mainClass) throw new Error(`В версии ${version.id} не указан mainClass`);

  const platform = options.platform ?? {
    os: platformOs(),
    osVersion: '',
    arch: process.arch,
    pathSeparator: process.platform === 'win32' ? ';' : ':',
  };

  const quickPlay = Boolean(options.server) && supportsQuickPlay(version);
  const features: Record<string, boolean> = {
    is_demo_user: false,
    has_custom_resolution: Boolean(options.resolution),
    has_quick_plays_support: false,
    is_quick_play_multiplayer: quickPlay,
    is_quick_play_singleplayer: false,
    is_quick_play_realms: false,
  };
  const ruleCtx = { os: platform.os, osVersion: platform.osVersion, arch: platform.arch, features };

  const clientJar = clientJarPath(options.versionsDir, options.versionName);
  const classpath = [...options.libraryClasspath, clientJar];
  const serverAddress = options.server ? `${options.server.host}:${options.server.port}` : '';

  const placeholders: Record<string, string> = {
    auth_player_name: options.auth.playerName,
    auth_uuid: options.auth.uuid.replace(/-/g, ''),
    auth_access_token: options.auth.accessToken,
    auth_session: options.auth.accessToken,
    auth_xuid: options.auth.xuid ?? '',
    clientid: options.auth.clientId ?? '',
    user_type: options.auth.userType ?? 'msa',
    user_properties: '{}',
    version_name: options.versionName,
    version_type: version.type,
    game_directory: options.gameDir,
    assets_root: options.assetsDir,
    game_assets: options.assetsDir,
    assets_index_name: version.assetIndex?.id ?? version.assets ?? 'legacy',
    natives_directory: options.nativesDir,
    library_directory: options.librariesDir,
    classpath: classpath.join(platform.pathSeparator),
    classpath_separator: platform.pathSeparator,
    launcher_name: options.launcherName,
    launcher_version: options.launcherVersion,
    primary_jar: clientJar,
    resolution_width: options.resolution ? String(options.resolution.width) : '',
    resolution_height: options.resolution ? String(options.resolution.height) : '',
    quickPlayMultiplayer: quickPlay ? serverAddress : '',
    quickPlaySingleplayer: '',
    quickPlayRealms: '',
    quickPlayPath: '',
  };

  const jvmRaw: Array<string | RuleArg> = version.arguments?.jvm?.length
    ? version.arguments.jvm
    : ['-Djava.library.path=${natives_directory}', '-cp', '${classpath}'];

  const expandedJvm = expandArgs(jvmRaw, ruleCtx).map((arg) => replacePlaceholders(arg, placeholders));
  const memoryArgs = [`-Xms${Math.min(512, options.memoryMb)}M`, `-Xmx${options.memoryMb}M`];
  const extra = options.extraJvmArgs ?? [];
  const javaArgs = [...memoryArgs, ...extra, ...expandedJvm];

  let gameArgs: string[];
  if (version.arguments?.game?.length) {
    gameArgs = expandArgs(version.arguments.game, ruleCtx).map((arg) => replacePlaceholders(arg, placeholders));
  } else {
    const legacy = (version.minecraftArguments ?? '')
      .split(/\s+/)
      .filter(Boolean)
      .map((arg) => replacePlaceholders(arg, placeholders));
    gameArgs = legacy;
  }

  // Versions without Quick Play support still accept the classic --server/--port pair.
  if (options.server && !quickPlay) {
    if (!gameArgs.includes('--server')) gameArgs.push('--server', options.server.host);
    if (!gameArgs.includes('--port')) gameArgs.push('--port', String(options.server.port));
  }

  // With Quick Play we deliberately skip --quickPlayPath, so make sure it is not emitted.
  if (quickPlay) {
    gameArgs = gameArgs.filter((arg, index) => arg !== '--quickPlayPath' && gameArgs[index - 1] !== '--quickPlayPath');
  }

  return {
    javaArgs,
    mainClass: version.mainClass,
    gameArgs,
    classpath,
    allArgs: [...javaArgs, version.mainClass, ...gameArgs],
    jvmArgCount: javaArgs.length,
  };
}
