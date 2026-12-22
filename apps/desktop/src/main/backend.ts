import type { BackendApi, Settings } from '@aura/shared';
import { HttpBackendApi } from '@aura/auth';
import { DemoBackend } from '@aura/mock-backend';

let demoInstance: DemoBackend | null = null;

/**
 * Selects the backend implementation. An empty `apiBaseUrl` means the built-in
 * demo backend; otherwise all calls go to the configured HTTP API.
 */
export function createBackend(settings: Settings): BackendApi {
  const url = settings.apiBaseUrl.trim();
  if (!url) {
    demoInstance ??= new DemoBackend();
    return demoInstance;
  }
  return new HttpBackendApi(url);
}
