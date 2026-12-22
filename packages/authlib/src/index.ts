import { join } from 'node:path';
import { downloadFile } from '@aura/downloader';

/** Pinned release. SHA-256 is taken from the official GitHub release digest. */
export const AUTHLIB_INJECTOR = {
  version: '1.2.8',
  fileName: 'authlib-injector-1.2.8.jar',
  url: 'https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar',
  sha256: '9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10',
  size: 349681,
} as const;

export interface EnsureAuthlibOptions {
  cacheDir: string;
  signal?: AbortSignal;
  onBytes?: (received: number, total: number | null) => void;
}

/** Downloads authlib-injector into the shared cache and verifies its SHA-256. */
export async function ensureAuthlibInjector(options: EnsureAuthlibOptions): Promise<string> {
  const dest = join(options.cacheDir, 'authlib', AUTHLIB_INJECTOR.fileName);
  await downloadFile(
    {
      url: AUTHLIB_INJECTOR.url,
      dest,
      size: AUTHLIB_INJECTOR.size,
      hash: { algorithm: 'sha256', value: AUTHLIB_INJECTOR.sha256 },
    },
    { signal: options.signal, onBytes: options.onBytes },
  );
  return dest;
}

export function validateYggdrasilRoot(root: string): string {
  const trimmed = root.trim();
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    throw new Error(`Некорректный адрес Yggdrasil API: ${root}`);
  }
  if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
    throw new Error('Yggdrasil API должен использовать http или https');
  }
  return trimmed.replace(/\/+$/, '');
}

/** JVM argument that enables the custom Yggdrasil authentication provider. */
export function buildAuthlibJvmArgs(jarPath: string, yggdrasilRoot: string): string[] {
  return [`-javaagent:${jarPath}=${validateYggdrasilRoot(yggdrasilRoot)}`];
}
