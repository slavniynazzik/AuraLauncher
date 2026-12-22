import type { Library, LibraryDownload, LibraryResolution, OSName, Rule, RuleContext } from './types';
import { MOJANG_LIBRARIES_URL } from './types';
import { join } from 'node:path';

export function platformOs(): OSName {
  if (process.platform === 'win32') return 'windows';
  if (process.platform === 'darwin') return 'osx';
  return 'linux';
}

function archMatches(ruleArch: string, arch: string): boolean {
  switch (ruleArch) {
    case 'x86':
      return arch === 'ia32' || arch === 'x86';
    case 'arm64':
      return arch === 'arm64';
    default:
      return ruleArch === arch;
  }
}

function osMatches(rule: Rule, ctx: RuleContext): boolean {
  if (!rule.os) return true;
  const { name, version, arch } = rule.os;
  if (name && name !== ctx.os) return false;
  if (version) {
    try {
      if (!new RegExp(version).test(ctx.osVersion)) return false;
    } catch {
      return false;
    }
  }
  if (arch && !archMatches(arch, ctx.arch)) return false;
  return true;
}

function featuresMatch(rule: Rule, ctx: RuleContext): boolean {
  if (!rule.features) return true;
  return Object.entries(rule.features).every(([key, expected]) => Boolean(ctx.features[key]) === Boolean(expected));
}

export function ruleMatches(rule: Rule, ctx: RuleContext): boolean {
  return osMatches(rule, ctx) && featuresMatch(rule, ctx);
}

/**
 * Mojang rule semantics: an empty rule list allows; otherwise a rule list starts as
 * "disallowed" and the last matching rule wins.
 */
export function rulesAllow(rules: Rule[] | undefined, ctx: RuleContext): boolean {
  if (!rules || rules.length === 0) return true;
  let allowed = false;
  for (const rule of rules) {
    if (ruleMatches(rule, ctx)) allowed = rule.action === 'allow';
  }
  return allowed;
}

export function libraryAllowed(library: Library, ctx: RuleContext): boolean {
  return rulesAllow(library.rules, ctx);
}

/** Builds a Maven repository path from coordinates like `group:artifact:version[:classifier]`. */
export function mavenToPath(coordinates: string): string {
  const [group, artifact, version, classifier] = coordinates.split(':');
  if (!group || !artifact || !version) throw new Error(`Некорректные координаты библиотеки: ${coordinates}`);
  const file = classifier ? `${artifact}-${version}-${classifier}.jar` : `${artifact}-${version}.jar`;
  return `${group.replace(/\./g, '/')}/${artifact}/${version}/${file}`;
}

function resolveNativeClassifier(library: Library, os: OSName, arch: string): LibraryDownload | null {
  const template = library.natives?.[os];
  if (!template) return null;
  const bits = arch === 'ia32' || arch === 'x86' ? '32' : '64';
  const classifier = template.replace('${arch}', bits);
  return library.downloads?.classifiers?.[classifier] ?? null;
}

export interface ResolveLibrariesOptions {
  librariesDir: string;
  ctx: RuleContext;
}

export function resolveLibraries(libraries: Library[], options: ResolveLibrariesOptions): LibraryResolution {
  const { librariesDir, ctx } = options;
  const seen = new Set<string>();
  const classpath: string[] = [];
  const downloads: Array<LibraryDownload & { dest: string }> = [];
  const nativeJars: Array<{ jarPath: string; exclude: string[] }> = [];

  const pushDownload = (artifact: LibraryDownload, isNative: boolean, exclude: string[]): string => {
    const dest = join(librariesDir, artifact.path);
    if (!seen.has(artifact.path)) {
      seen.add(artifact.path);
      downloads.push({ ...artifact, dest });
    }
    if (isNative) {
      nativeJars.push({ jarPath: dest, exclude });
    } else {
      classpath.push(dest);
    }
    return dest;
  };

  for (const library of libraries) {
    if (!libraryAllowed(library, ctx)) continue;

    // Legacy libraries with an explicit natives map: artifact goes on the classpath,
    // the classifier jar is unpacked into the natives directory.
    const nativeArtifact = library.natives ? resolveNativeClassifier(library, ctx.os, ctx.arch) : null;
    if (library.natives) {
      if (library.downloads?.artifact) pushDownload(library.downloads.artifact, false, []);
      if (nativeArtifact) pushDownload(nativeArtifact, true, library.extract?.exclude ?? ['META-INF/']);
      continue;
    }

    const artifact = library.downloads?.artifact;
    if (artifact) {
      pushDownload(artifact, false, []);
      continue;
    }

    // Some (mostly modded) libraries only specify Maven coordinates.
    if (library.name) {
      const path = mavenToPath(library.name);
      pushDownload(
        { path, url: `${library.url ?? MOJANG_LIBRARIES_URL}${path}`, sha1: '', size: 0 },
        false,
        [],
      );
    }
  }

  return { classpath, downloads, nativeJars };
}
