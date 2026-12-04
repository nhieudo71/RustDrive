import type { User, UserRole } from './api/types';

export const REMEMBERED_ACCOUNTS_KEY = 'rustdrive.accounts.v1';

export interface RememberedAccount {
  username: string;
  role: UserRole;
  lastUsedAt: string;
}

const VALID_ROLES = new Set<UserRole>(['admin', 'user']);

function safeGetStorage(): Storage | null {
  try {
    if (typeof window !== 'undefined' && window.localStorage) {
      return window.localStorage;
    }
  } catch {
    // ignore storage access errors
  }
  return null;
}

function normalizeList(raw: unknown): RememberedAccount[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Map<string, RememberedAccount>();
  for (const entry of raw) {
    if (!entry || typeof entry !== 'object') continue;
    const obj = entry as Record<string, unknown>;
    const username = typeof obj.username === 'string' ? obj.username.trim() : '';
    const role = typeof obj.role === 'string' && VALID_ROLES.has(obj.role as UserRole)
      ? (obj.role as UserRole)
      : null;
    const lastUsedAt = typeof obj.lastUsedAt === 'string' && obj.lastUsedAt
      ? obj.lastUsedAt
      : new Date(0).toISOString();
    if (!username || !role) continue;
    const prev = seen.get(username);
    if (!prev || lastUsedAt.localeCompare(prev.lastUsedAt) > 0) {
      // Strictly whitelist only non-sensitive fields
      seen.set(username, { username, role, lastUsedAt });
    }
  }
  return Array.from(seen.values()).sort((a, b) => b.lastUsedAt.localeCompare(a.lastUsedAt));
}

export function loadRememberedAccounts(storage: Storage | null = safeGetStorage()): RememberedAccount[] {
  if (!storage) return [];
  try {
    const raw = storage.getItem(REMEMBERED_ACCOUNTS_KEY);
    if (!raw) return [];
    return normalizeList(JSON.parse(raw));
  } catch {
    return [];
  }
}

function saveRememberedAccounts(
  list: RememberedAccount[],
  storage: Storage | null = safeGetStorage()
): void {
  if (!storage) return;
  try {
    // Strip any accidental extra properties before persisting
    const sanitized = list.map((item) => ({
      username: item.username,
      role: item.role,
      lastUsedAt: item.lastUsedAt,
    }));
    storage.setItem(REMEMBERED_ACCOUNTS_KEY, JSON.stringify(sanitized));
  } catch {
    // ignore quota errors
  }
}

export function rememberAccount(
  user: Pick<User, 'username' | 'role'>,
  nowIso = new Date().toISOString(),
  storage: Storage | null = safeGetStorage()
): RememberedAccount[] {
  const username = user.username.trim();
  if (!username) return loadRememberedAccounts(storage);
  const current = loadRememberedAccounts(storage).filter((a) => a.username !== username);
  const next = normalizeList([
    { username, role: user.role, lastUsedAt: nowIso },
    ...current,
  ]);
  saveRememberedAccounts(next, storage);
  return next;
}

export function removeRememberedAccount(
  username: string,
  storage: Storage | null = safeGetStorage()
): RememberedAccount[] {
  const next = loadRememberedAccounts(storage).filter((a) => a.username !== username);
  saveRememberedAccounts(next, storage);
  return next;
}

export function clearRememberedAccounts(storage: Storage | null = safeGetStorage()): void {
  if (!storage) return;
  try {
    storage.removeItem(REMEMBERED_ACCOUNTS_KEY);
  } catch {
    // ignore
  }
}

/**
 * Validates password change inputs before calling POST /api/v1/account/password.
 * Returns null if valid, or a Vietnamese error message if invalid.
 */
export function validatePasswordChange(
  currentPassword: string,
  newPassword: string,
  confirmPassword: string
): string | null {
  if (!currentPassword) {
    return 'Vui lòng nhập mật khẩu hiện tại';
  }
  if (newPassword.length < 8) {
    return 'Mật khẩu mới phải có ít nhất 8 ký tự';
  }
  if (newPassword === currentPassword) {
    return 'Mật khẩu mới phải khác mật khẩu hiện tại';
  }
  if (newPassword !== confirmPassword) {
    return 'Xác nhận mật khẩu mới không khớp';
  }
  return null;
}

export function parseUserAgentSummary(ua: string | null | undefined): string {
  if (!ua) return 'Trình duyệt không xác định';
  let browser = 'Trình duyệt';
  if (/Edg\//i.test(ua)) browser = 'Edge';
  else if (/Firefox\//i.test(ua)) browser = 'Firefox';
  else if (/Chrome\//i.test(ua)) browser = 'Chrome';
  else if (/Safari\//i.test(ua)) browser = 'Safari';

  let os = 'Thiết bị khác';
  if (/Android/i.test(ua)) os = 'Android';
  else if (/iPhone|iPad|iOS/i.test(ua)) os = 'iOS';
  else if (/Windows/i.test(ua)) os = 'Windows';
  else if (/Mac OS X|Macintosh/i.test(ua)) os = 'macOS';
  else if (/Linux/i.test(ua)) os = 'Linux';

  return `${browser} · ${os}`;
}

class AccountsStore {
  #items: RememberedAccount[] = loadRememberedAccounts();
  #listeners = new Set<(accounts: RememberedAccount[]) => void>();

  get items(): RememberedAccount[] {
    return this.#items;
  }

  remember(user: Pick<User, 'username' | 'role'>): void {
    this.#items = rememberAccount(user);
    this.#emit();
  }

  remove(username: string): void {
    this.#items = removeRememberedAccount(username);
    this.#emit();
  }

  clear(): void {
    clearRememberedAccounts();
    this.#items = [];
    this.#emit();
  }

  subscribe(fn: (accounts: RememberedAccount[]) => void): () => void {
    this.#listeners.add(fn);
    fn(this.#items);
    return () => this.#listeners.delete(fn);
  }

  #emit(): void {
    for (const fn of this.#listeners) fn(this.#items);
  }
}

export const accountsStore = new AccountsStore();
