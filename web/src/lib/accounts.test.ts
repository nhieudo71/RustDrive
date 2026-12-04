import { describe, expect, it, beforeEach } from 'vitest';
import {
  REMEMBERED_ACCOUNTS_KEY,
  clearRememberedAccounts,
  loadRememberedAccounts,
  parseUserAgentSummary,
  rememberAccount,
  removeRememberedAccount,
  validatePasswordChange,
} from './accounts';

function createMemoryStorage(): Storage {
  const map = new Map<string, string>();
  return {
    get length() {
      return map.size;
    },
    clear() {
      map.clear();
    },
    getItem(key: string) {
      return map.get(key) ?? null;
    },
    key(index: number) {
      return Array.from(map.keys())[index] ?? null;
    },
    removeItem(key: string) {
      map.delete(key);
    },
    setItem(key: string, value: string) {
      map.set(key, value);
    },
  };
}

describe('remembered accounts store', () => {
  let storage: Storage;

  beforeEach(() => {
    storage = createMemoryStorage();
  });

  it('remembers accounts, deduplicates by username, and sorts newest first', () => {
    rememberAccount({ username: 'admin', role: 'admin' }, '2026-12-01T10:00:00.000Z', storage);
    rememberAccount({ username: 'lananh', role: 'user' }, '2026-12-02T10:00:00.000Z', storage);
    const updated = rememberAccount(
      { username: 'admin', role: 'admin' },
      '2026-12-03T10:00:00.000Z',
      storage
    );

    expect(updated).toHaveLength(2);
    expect(updated[0]).toEqual({
      username: 'admin',
      role: 'admin',
      lastUsedAt: '2026-12-03T10:00:00.000Z',
    });
    expect(updated[1].username).toBe('lananh');
  });

  it('never persists passwords or tokens in localStorage', () => {
    const dirtyUser = {
      username: 'admin',
      role: 'admin' as const,
      password: 'super-secret-password',
      token: 'jwt-or-session-token',
      device_token: 'secret-device-token',
    };
    rememberAccount(dirtyUser, '2026-12-03T10:00:00.000Z', storage);

    const raw = storage.getItem(REMEMBERED_ACCOUNTS_KEY);
    expect(raw).toBeTruthy();
    expect(raw).not.toContain('super-secret-password');
    expect(raw).not.toContain('jwt-or-session-token');
    expect(raw).not.toContain('secret-device-token');

    const parsed = JSON.parse(raw!) as Record<string, unknown>[];
    expect(Object.keys(parsed[0]).sort()).toEqual(['lastUsedAt', 'role', 'username']);
  });

  it('removes a single remembered account and can clear all', () => {
    rememberAccount({ username: 'admin', role: 'admin' }, '2026-12-01T10:00:00.000Z', storage);
    rememberAccount({ username: 'lananh', role: 'user' }, '2026-12-02T10:00:00.000Z', storage);

    const afterRemove = removeRememberedAccount('admin', storage);
    expect(afterRemove.map((a) => a.username)).toEqual(['lananh']);

    clearRememberedAccounts(storage);
    expect(loadRememberedAccounts(storage)).toEqual([]);
  });

  it('ignores malformed JSON in storage safely', () => {
    storage.setItem(REMEMBERED_ACCOUNTS_KEY, '{not-valid-json');
    expect(loadRememberedAccounts(storage)).toEqual([]);
  });
});

describe('validatePasswordChange', () => {
  it('enforces required fields, min length, difference from current, and confirmation', () => {
    expect(validatePasswordChange('', 'NewPass123!', 'NewPass123!')).toContain('hiện tại');
    expect(validatePasswordChange('OldPass1!', 'short', 'short')).toContain('8 ký tự');
    expect(validatePasswordChange('SamePass1!', 'SamePass1!', 'SamePass1!')).toContain('khác');
    expect(validatePasswordChange('OldPass1!', 'NewPass123!', 'Mismatch123!')).toContain('không khớp');
    expect(validatePasswordChange('OldPass1!', 'NewPass123!', 'NewPass123!')).toBeNull();
  });
});

describe('parseUserAgentSummary', () => {
  it('extracts browser and OS concisely', () => {
    expect(
      parseUserAgentSummary(
        'Mozilla/5.0 (Linux; Android 14; Pixel 7 Pro) Chrome/130.0.0.0 Mobile Safari/537.36'
      )
    ).toBe('Chrome · Android');
    expect(
      parseUserAgentSummary(
        'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/131.0.0.0 Safari/537.36'
      )
    ).toBe('Chrome · Windows');
  });
});
