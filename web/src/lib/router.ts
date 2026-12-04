export type RouteMatch =
  | { name: 'setup' }
  | { name: 'login'; redirectTo: string }
  | { name: 'drive'; folderId: number | null }
  | { name: 'recent' }
  | { name: 'starred' }
  | { name: 'shared' }
  | { name: 'trash' }
  | { name: 'search'; q: string; kind: string; mimePrefix: string }
  | { name: 'admin-system' }
  | { name: 'admin-connectivity' }
  | { name: 'admin-users' }
  | { name: 'account' }
  | { name: 'public-share'; token: string };

export function parseLocation(pathname: string, search = ''): RouteMatch {
  const cleanPath = pathname.replace(/\/+$/, '') || '/';
  const params = new URLSearchParams(search);

  if (cleanPath === '/setup') {
    return { name: 'setup' };
  }
  if (cleanPath === '/login') {
    const redirect = params.get('redirect') || '/drive';
    return { name: 'login', redirectTo: redirect.startsWith('/') ? redirect : '/drive' };
  }
  if (cleanPath.startsWith('/s/')) {
    const token = decodeURIComponent(cleanPath.slice(3));
    return { name: 'public-share', token };
  }
  if (cleanPath === '/' || cleanPath === '/drive') {
    return { name: 'drive', folderId: null };
  }
  if (cleanPath.startsWith('/drive/folder/')) {
    const rawId = cleanPath.slice('/drive/folder/'.length);
    const id = Number(rawId);
    return { name: 'drive', folderId: Number.isInteger(id) && id > 0 ? id : null };
  }
  if (cleanPath === '/recent') return { name: 'recent' };
  if (cleanPath === '/starred') return { name: 'starred' };
  if (cleanPath === '/shared') return { name: 'shared' };
  if (cleanPath === '/trash') return { name: 'trash' };
  if (cleanPath === '/search') {
    return {
      name: 'search',
      q: params.get('q') ?? '',
      kind: params.get('kind') ?? '',
      mimePrefix: params.get('mime_prefix') ?? '',
    };
  }
  if (cleanPath === '/admin/system' || cleanPath === '/system') {
    return { name: 'admin-system' };
  }
  if (cleanPath === '/admin/connectivity' || cleanPath === '/connectivity') {
    return { name: 'admin-connectivity' };
  }
  if (cleanPath === '/admin/users' || cleanPath === '/users') {
    return { name: 'admin-users' };
  }
  if (cleanPath === '/account') {
    return { name: 'account' };
  }

  return { name: 'drive', folderId: null };
}

class Router {
  #current: RouteMatch =
    typeof window !== 'undefined'
      ? parseLocation(window.location.pathname, window.location.search)
      : { name: 'drive', folderId: null };
  #listeners = new Set<(route: RouteMatch) => void>();

  constructor() {
    if (typeof window !== 'undefined') {
      window.addEventListener('popstate', () => {
        this.#current = parseLocation(window.location.pathname, window.location.search);
        this.#emit();
      });
    }
  }

  get current(): RouteMatch {
    return this.#current;
  }

  navigate(to: string, options?: { replace?: boolean }): void {
    if (typeof window === 'undefined') return;
    const url = new URL(to, window.location.origin);
    if (options?.replace) {
      window.history.replaceState({}, '', url.pathname + url.search);
    } else {
      window.history.pushState({}, '', url.pathname + url.search);
    }
    this.#current = parseLocation(url.pathname, url.search);
    this.#emit();
  }

  subscribe(fn: (route: RouteMatch) => void): () => void {
    this.#listeners.add(fn);
    fn(this.#current);
    return () => this.#listeners.delete(fn);
  }

  #emit(): void {
    for (const fn of this.#listeners) fn(this.#current);
  }
}

export const router = new Router();
