import AdmZip from 'adm-zip';
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, resolve, sep } from 'node:path';

/**
 * Extracts native libraries from a jar into `destDir`, skipping excluded prefixes
 * (e.g. META-INF/) and protecting against path traversal.
 */
export async function extractNatives(jarPath: string, destDir: string, exclude: string[] = ['META-INF/']): Promise<number> {
  const zip = new AdmZip(jarPath);
  const root = resolve(destDir);
  let extracted = 0;

  for (const entry of zip.getEntries()) {
    if (entry.isDirectory) continue;
    const name = entry.entryName.replace(/\\/g, '/');
    if (!name || name.startsWith('/') || name.includes('..')) continue;
    if (exclude.some((prefix) => name.startsWith(prefix))) continue;

    const target = resolve(root, name);
    if (target !== root && !target.startsWith(root + sep)) continue;

    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, entry.getData());
    extracted += 1;
  }
  return extracted;
}
