import { describe, expect, it } from 'vitest';
import { loginSchema, settingsPatchSchema } from '../src/index';

describe('loginSchema', () => {
  it('accepts valid credentials and trims the login', () => {
    const parsed = loginSchema.parse({ login: '  Steve_99 ', password: 'secret' });
    expect(parsed).toEqual({ login: 'Steve_99', password: 'secret' });
  });

  it('rejects short or missing credentials', () => {
    expect(loginSchema.safeParse({ login: 'a', password: 'secret' }).success).toBe(false);
    expect(loginSchema.safeParse({ login: 'Steve', password: '123' }).success).toBe(false);
    expect(loginSchema.safeParse({ login: 42, password: 'secret' }).success).toBe(false);
    expect(loginSchema.safeParse(null).success).toBe(false);
  });
});

describe('settingsPatchSchema', () => {
  it('accepts a partial valid patch', () => {
    expect(settingsPatchSchema.parse({ memoryMb: 4096 })).toEqual({ memoryMb: 4096 });
    expect(settingsPatchSchema.parse({ apiBaseUrl: 'https://api.aura-craft.example' })).toEqual({
      apiBaseUrl: 'https://api.aura-craft.example',
    });
    expect(settingsPatchSchema.parse({ apiBaseUrl: '' }).apiBaseUrl).toBe('');
    expect(settingsPatchSchema.parse({ javaPath: '', minimizeOnLaunch: false })).toEqual({
      javaPath: '',
      minimizeOnLaunch: false,
    });
  });

  it('rejects out-of-range memory, non-http URLs and unknown keys', () => {
    expect(settingsPatchSchema.safeParse({ memoryMb: 512 }).success).toBe(false);
    expect(settingsPatchSchema.safeParse({ memoryMb: 32768 }).success).toBe(false);
    expect(settingsPatchSchema.safeParse({ memoryMb: 4096.5 }).success).toBe(false);
    expect(settingsPatchSchema.safeParse({ apiBaseUrl: 'ftp://example.com' }).success).toBe(false);
    expect(settingsPatchSchema.safeParse({ apiBaseUrl: 'not a url' }).success).toBe(false);
    expect(settingsPatchSchema.safeParse({ unknownKey: true }).success).toBe(false);
  });
});
