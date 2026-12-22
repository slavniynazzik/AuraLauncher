export type OSName = 'windows' | 'osx' | 'linux';

export interface RuleOs {
  name?: string;
  version?: string;
  arch?: string;
}

export interface Rule {
  action: 'allow' | 'disallow';
  os?: RuleOs;
  features?: Record<string, boolean>;
}

export interface LibraryDownload {
  path: string;
  sha1: string;
  size: number;
  url: string;
}

export interface Library {
  name: string;
  downloads?: {
    artifact?: LibraryDownload;
    classifiers?: Record<string, LibraryDownload>;
  };
  natives?: Record<string, string>;
  rules?: Rule[];
  extract?: { exclude?: string[] };
  url?: string;
}

export interface RuleArg {
  rules?: Rule[];
  value: string | string[];
}

export interface VersionJson {
  id: string;
  type: string;
  inheritsFrom?: string;
  mainClass?: string;
  assets?: string;
  assetIndex?: { id: string; sha1: string; size: number; totalSize?: number; url: string };
  downloads?: { client?: LibraryDownload; client_mappings?: LibraryDownload };
  javaVersion?: { component: string; majorVersion: number };
  libraries: Library[];
  arguments?: { game?: Array<string | RuleArg>; jvm?: Array<string | RuleArg> };
  minecraftArguments?: string;
  logging?: { client?: { argument: string; file: { id: string; sha1: string; size: number; url: string }; type: string } };
  releaseTime?: string;
  time?: string;
  minimumLauncherVersion?: number;
}

export interface VersionManifestEntry {
  id: string;
  type: string;
  url: string;
  sha1: string;
  time: string;
  releaseTime: string;
}

export interface VersionManifest {
  latest: { release: string; snapshot: string };
  versions: VersionManifestEntry[];
}

export interface AssetIndex {
  objects: Record<string, { hash: string; size: number }>;
}

export interface RuleContext {
  os: OSName;
  osVersion: string;
  arch: string;
  features: Record<string, boolean>;
}

export interface LibraryResolution {
  /** Artifacts that must be on the classpath, as absolute paths. */
  classpath: string[];
  /** Downloads for every needed artifact. */
  downloads: Array<LibraryDownload & { dest: string }>;
  /** Legacy native jars to unpack before launch. */
  nativeJars: Array<{ jarPath: string; exclude: string[] }>;
}

export interface AssetDownload {
  /** Absolute destination inside the shared cache. */
  dest: string;
  url: string;
  sha1: string;
  size: number;
}

export interface LaunchOptions {
  version: VersionJson;
  versionName: string;
  gameDir: string;
  assetsDir: string;
  librariesDir: string;
  nativesDir: string;
  versionsDir: string;
  /** Absolute classpath entries for libraries only (the client jar is appended automatically). */
  libraryClasspath: string[];
  memoryMb: number;
  launcherName: string;
  launcherVersion: string;
  auth: {
    playerName: string;
    uuid: string;
    accessToken: string;
    userType?: string;
    clientId?: string;
    xuid?: string;
  };
  server?: { host: string; port: number };
  extraJvmArgs?: string[];
  resolution?: { width: number; height: number };
  /** Injected for tests. */
  platform?: { os: OSName; osVersion: string; arch: string; pathSeparator: string };
}

export interface BuiltLaunch {
  javaArgs: string[];
  mainClass: string;
  gameArgs: string[];
  classpath: string[];
  /** All arguments after the Java executable. */
  allArgs: string[];
  jvmArgCount: number;
}

export const MOJANG_MANIFEST_URL =
  'https://piston-meta.mojang.com/mc/game/version_manifest_v2.json';
export const MOJANG_RESOURCES_URL = 'https://resources.download.minecraft.net';
export const MOJANG_LIBRARIES_URL = 'https://libraries.minecraft.net/';
