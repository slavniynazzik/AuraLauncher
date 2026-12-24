import { describe, expect, it } from 'vitest';
import { loginSchema, profilePatchSchema, registerSchema, settingsPatchSchema } from '../src/index';

describe('loginSchema', () => {
  it('accepts valid credentials and trims the login', () => {
    const parsed = loginSchema.parse({ login: '  Steve_99 ', password: 'secret1' });
    expect(parsed).toEqual({ login: 'Steve_99', password: 'secret1' });
  });

  it('rejects short or missing credentials', () => {
    expect(loginSchema.safeParse({ login: 'a', password: 'secret1' }).success).toBe(false);
    expect(loginSchema.safeParse({ login: 'Steve', password: '123' }).success).toBe(false);
    expect(loginSchema.safeParse({ login: 42, password: 'secret1' }).success).toBe(false);
    expect(loginSchema.safeParse(null).success).toBe(false);
  });
});

describe('registerSchema', () => {
  it('accepts a valid login and password', () => {
    expect(registerSchema.parse({ login: ' Aura_Player1 ', password: 'secret1' })).toEqual({
      login: 'Aura_Player1',
      password: 'secret1',
    });
  });

  it('rejects bad logins and short passwords', () => {
    expect(registerSchema.safeParse({ login: 'ab', password: 'secret1' }).success).toBe(false);
    expect(registerSchema.safeParse({ login: 'a'.repeat(17), password: 'secret1' }).success).toBe(false);
    expect(registerSchema.safeParse({ login: 'bad login', password: 'secret1' }).success).toBe(false);
    expect(registerSchema.safeParse({ login: 'кириллица', password: 'secret1' }).success).toBe(false);
    expect(registerSchema.safeParse({ login: 'Valid_1', password: '12345' }).success).toBe(false);
    expect(registerSchema.safeParse({ login: 'Valid_1', password: 'x'.repeat(129) }).success).toBe(false);
  });
});

describe('profilePatchSchema', () => {
  it('accepts PNG data URLs, https links, clearing and the skin model', () => {
    expect(profilePatchSchema.parse({ skinModel: 'slim' })).toEqual({ skinModel: 'slim' });
    expect(profilePatchSchema.parse({ skinUrl: '' }).skinUrl).toBe('');
    expect(profilePatchSchema.parse({ skinUrl: 'https://cdn.example/skin.png' }).skinUrl).toBe(
      'https://cdn.example/skin.png',
    );
    expect(profilePatchSchema.parse({ skinUrl: 'data:image/png;base64,iVBORw0KGgo=' }).skinUrl).toMatch(/^data:/);
  });

  it('rejects other formats, oversized payloads and unknown keys', () => {
    expect(profilePatchSchema.safeParse({ skinUrl: 'http://cdn.example/skin.png' }).success).toBe(false);
    expect(profilePatchSchema.safeParse({ skinUrl: 'data:image/jpeg;base64,AAAA' }).success).toBe(false);
    expect(profilePatchSchema.safeParse({ skinUrl: 'javascript:alert(1)' }).success).toBe(false);
    expect(profilePatchSchema.safeParse({ skinUrl: `data:image/png;base64,${'A'.repeat(400_000)}` }).success).toBe(false);
    expect(profilePatchSchema.safeParse({ skinModel: 'wide' }).success).toBe(false);
    expect(profilePatchSchema.safeParse({ role: 'admin' }).success).toBe(false);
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
