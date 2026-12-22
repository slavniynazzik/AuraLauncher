import { app } from 'electron';
import { join } from 'node:path';
import { APP_NAME } from '@aura/shared';

export interface AppPaths {
  userData: string;
  instanceDir: string;
  settingsFile: string;
  sessionFile: string;
  statsFile: string;
  /** Shared, content-addressed cache (libraries, assets, Java, authlib-injector). */
  cacheDir: string;
  librariesDir: string;
  assetsDir: string;
  versionsDir: string;
  nativesDir: string;
}

/**
 * Config and small data stay in %APPDATA%\AuraLauncher, while large downloadable
 * artifacts go to %LOCALAPPDATA%\AuraLauncher\cache so they do not roam.
 */
export function getPaths(): AppPaths {
  const userData = app.getPath('userData');
  const localAppData = process.env.LOCALAPPDATA || join(app.getPath('home'), 'AppData', 'Local');
  const cacheDir = join(localAppData, APP_NAME, 'cache');
  const instanceDir = join(userData, 'instances', 'main');

  return {
    userData,
    instanceDir,
    settingsFile: join(userData, 'config', 'settings.json'),
    sessionFile: join(userData, 'config', 'session.bin'),
    statsFile: join(userData, 'data', 'stats.json'),
    cacheDir,
    librariesDir: join(cacheDir, 'libraries'),
    assetsDir: join(cacheDir, 'assets'),
    versionsDir: join(cacheDir, 'versions'),
    nativesDir: join(userData, 'instances', 'main', 'natives'),
  };
}
