import { describe, expect, it } from 'vitest';
import { describeLaunchError } from '../src/main/launcher';

describe('describeLaunchError', () => {
  it('turns bare Node fetch failures into an actionable message and keeps the code', () => {
    const error = new TypeError('fetch failed');
    (error as { cause?: unknown }).cause = { code: 'UND_ERR_CONNECT_TIMEOUT' };
    const text = describeLaunchError(error);
    expect(text).toMatch(/Нет соединения с сервером загрузки/);
    expect(text).toContain('UND_ERR_CONNECT_TIMEOUT');

    expect(describeLaunchError(new TypeError('fetch failed'))).toMatch(/Нет соединения с сервером загрузки\./);
  });

  it('passes through other errors unchanged', () => {
    expect(describeLaunchError(new Error('Adoptium API вернул HTTP 503'))).toBe('Adoptium API вернул HTTP 503');
    expect(describeLaunchError('boom')).toBe('boom');
  });
});
