import { readFile, rm } from 'node:fs/promises';
import { safeStorage } from 'electron';
import type { Session } from '@aura/shared';
import { writeBufferAtomic } from './store';

/**
 * Persists the session in the main process only. On Windows the payload is
 * encrypted with DPAPI via Electron safeStorage; we never expose tokens to the renderer.
 */
export async function loadStoredSession(file: string): Promise<Session | null> {
  try {
    const raw = await readFile(file);
    if (raw.length < 8) return null;
    let json: string;
    if (safeStorage.isEncryptionAvailable()) {
      json = safeStorage.decryptString(raw);
    } else {
      json = raw.toString('utf8');
    }
    const session = JSON.parse(json) as Session;
    if (!session?.accessToken || !session?.refreshToken || !session?.profile?.uuid) return null;
    return session;
  } catch {
    return null;
  }
}

export async function saveStoredSession(file: string, session: Session): Promise<void> {
  const json = JSON.stringify(session);
  const data = safeStorage.isEncryptionAvailable()
    ? safeStorage.encryptString(json)
    : Buffer.from(json, 'utf8');
  await writeBufferAtomic(file, data);
}

export async function clearStoredSession(file: string): Promise<void> {
  await rm(file, { force: true }).catch(() => undefined);
}
