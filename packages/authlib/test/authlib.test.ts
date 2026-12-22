import { describe, expect, it } from 'vitest';
import { AUTHLIB_INJECTOR, buildAuthlibJvmArgs, validateYggdrasilRoot } from '../src/index';

describe('authlib-injector', () => {
  it('keeps the pinned release metadata', () => {
    expect(AUTHLIB_INJECTOR.version).toBe('1.2.8');
    expect(AUTHLIB_INJECTOR.sha256).toBe('9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10');
    expect(AUTHLIB_INJECTOR.size).toBe(349681);
    expect(AUTHLIB_INJECTOR.url).toContain('authlib-injector-1.2.8.jar');
  });

  it('validates and normalises the Yggdrasil root', () => {
    expect(validateYggdrasilRoot('  https://auth.aura-craft.example/api/// ')).toBe(
      'https://auth.aura-craft.example/api',
    );
    expect(validateYggdrasilRoot('http://localhost:8080')).toBe('http://localhost:8080');
  });

  it('rejects non-http schemes and garbage', () => {
    expect(() => validateYggdrasilRoot('ftp://example.com')).toThrow(/http/);
    expect(() => validateYggdrasilRoot('javascript:alert(1)')).toThrow(/http/);
    expect(() => validateYggdrasilRoot('not a url')).toThrow(/Некорректный/);
    expect(() => validateYggdrasilRoot('')).toThrow();
  });

  it('builds the -javaagent argument', () => {
    expect(buildAuthlibJvmArgs('C:/cache/authlib/authlib-injector-1.2.8.jar', 'https://auth.example/api/')).toEqual([
      '-javaagent:C:/cache/authlib/authlib-injector-1.2.8.jar=https://auth.example/api',
    ]);
  });
});
