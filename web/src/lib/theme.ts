export type ThemeMode = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'rustdrive.theme';

function loadInitialTheme(): ThemeMode {
  if (typeof window === 'undefined') return 'system';
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      return saved;
    }
  } catch {
    // Ignore storage errors in restricted contexts
  }
  return 'system';
}

export function applyThemeToDom(mode: ThemeMode): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (mode === 'system') {
    root.removeAttribute('data-theme');
  } else {
    root.setAttribute('data-theme', mode);
  }
  const metaTheme = document.querySelector('meta[name="theme-color"]');
  if (metaTheme) {
    const prefersDark =
      mode === 'dark' ||
      (mode === 'system' &&
        typeof window !== 'undefined' &&
        window.matchMedia?.('(prefers-color-scheme: dark)').matches);
    metaTheme.setAttribute('content', prefersDark ? '#131314' : '#1A73E8');
  }
}

class ThemeStore {
  #mode: ThemeMode = loadInitialTheme();
  #listeners = new Set<(mode: ThemeMode) => void>();

  constructor() {
    applyThemeToDom(this.#mode);
  }

  get mode(): ThemeMode {
    return this.#mode;
  }

  setMode(next: ThemeMode): void {
    this.#mode = next;
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore
    }
    applyThemeToDom(next);
    for (const fn of this.#listeners) fn(next);
  }

  cycle(): ThemeMode {
    const order: ThemeMode[] = ['light', 'dark', 'system'];
    const idx = order.indexOf(this.#mode);
    const next = order[(idx + 1) % order.length];
    this.setMode(next);
    return next;
  }

  subscribe(fn: (mode: ThemeMode) => void): () => void {
    this.#listeners.add(fn);
    fn(this.#mode);
    return () => this.#listeners.delete(fn);
  }
}

export const themeStore = new ThemeStore();
