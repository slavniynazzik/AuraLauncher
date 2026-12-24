import { describe, expect, it } from 'vitest';
import {
  MAX_CLIENT_FILE_BASE64_LENGTH,
  clientFilePathPayloadSchema,
  isValidClientFilePath,
  loginSchema,
  newClientFileSchema,
  profilePatchSchema,
  registerSchema,
  settingsPatchSchema,
  whitelistPayloadSchema,
} from '../src/index';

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

describe('client file validation', () => {
  it('accepts mods/*.jar and resourcepacks/*.zip one level deep', () => {
    expect(isValidClientFilePath('mods/sodium-0.6.1.jar')).toBe(true);
    expect(isValidClientFilePath('mods/My Mod (1.21)+.JAR')).toBe(true);
    expect(isValidClientFilePath('resourcepacks/AuraPack.zip')).toBe(true);
    expect(isValidClientFilePath('mods/example.jar ')).toBe(false); // raw validator does not trim
    expect(clientFilePathPayloadSchema.parse({ path: ' mods/example.jar ' }).path).toBe(
      'mods/example.jar',
    );
  });

  it('rejects traversal, wrong folders, extensions and nested paths', () => {
    for (const bad of [
      '../evil.jar',
      'mods/../../evil.jar',
      'mods\\evil.jar',
      '/mods/evil.jar',
      'mods/sub/evil.jar',
      'mods/evil.zip',
      'resourcepacks/evil.jar',
      'mods/.hidden.jar',
      'mods/evil..jar',
      'mods/.jar',
      'config/evil.jar',
      'mods/',
      'mods/bad name$.jar',
    ]) {
      expect(isValidClientFilePath(bad), bad).toBe(false);
    }
  });

  it('newClientFileSchema requires exactly one source and a valid URL', () => {
    expect(newClientFileSchema.parse({ path: 'mods/a.jar', url: 'https://cdn.example/a.jar' })).toEqual({
      path: 'mods/a.jar',
      url: 'https://cdn.example/a.jar',
    });
    expect(newClientFileSchema.parse({ path: 'mods/a.jar', contentBase64: 'AAAA' })).toEqual({
      path: 'mods/a.jar',
      contentBase64: 'AAAA',
    });
    expect(newClientFileSchema.safeParse({ path: 'mods/a.jar' }).success).toBe(false);
    expect(
      newClientFileSchema.safeParse({
        path: 'mods/a.jar',
        url: 'https://cdn.example/a.jar',
        contentBase64: 'AAAA',
      }).success,
    ).toBe(false);
    expect(newClientFileSchema.safeParse({ path: 'mods/a.jar', url: 'ftp://cdn.example/a.jar' }).success).toBe(
      false,
    );
    expect(
      newClientFileSchema.safeParse({
        path: 'mods/a.jar',
        contentBase64: `A${'A'.repeat(MAX_CLIENT_FILE_BASE64_LENGTH)}`,
      }).success,
    ).toBe(false);
    expect(newClientFileSchema.safeParse({ path: '../a.jar', url: 'https://x.test/a.jar' }).success).toBe(
      false,
    );
    expect(
      newClientFileSchema.safeParse({ path: 'mods/a.jar', url: 'https://x.test/a.jar', extra: 1 }).success,
    ).toBe(false);
  });

  it('whitelistPayloadSchema trims and validates nicknames', () => {
    expect(whitelistPayloadSchema.parse({ name: '  Steve_99 ' })).toEqual({ name: 'Steve_99' });
    expect(whitelistPayloadSchema.safeParse({ name: 'ab' }).success).toBe(false);
    expect(whitelistPayloadSchema.safeParse({ name: 'a'.repeat(17) }).success).toBe(false);
    expect(whitelistPayloadSchema.safeParse({ name: 'bad name' }).success).toBe(false);
    expect(whitelistPayloadSchema.safeParse({ name: 'кириллица' }).success).toBe(false);
    expect(whitelistPayloadSchema.safeParse({ name: 'Steve', uuid: 'x' }).success).toBe(false);
  });
});
