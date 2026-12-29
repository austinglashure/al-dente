// Talking to the local API. The session token comes from the URL the CLI
// opened (`/?token=…`); it is kept in sessionStorage, removed from the
// address bar, and sent as a header on every API call.

import type { Envelope, FindResult, Payload, ShowResult } from './types';

const TOKEN_KEY = 'aldente-token';

/** The most modules drawn at once. */
const MAX_MODULES = 300;

/** Reads the token from `search` (preferred) or `stored`.
 *  Example: `tokenFrom('?token=abc', null)` is `'abc'`. */
export function tokenFrom(search: string, stored: string | null): string {
  return new URLSearchParams(search).get('token') ?? stored ?? '';
}

/** Takes the token from the page URL, stores it, and strips it from the address bar.
 *  Example: on `/?token=abc` returns `'abc'` and leaves the URL as `/`. */
export function initToken(): string {
  const token = tokenFrom(window.location.search, window.sessionStorage.getItem(TOKEN_KEY));
  if (token) window.sessionStorage.setItem(TOKEN_KEY, token);
  if (window.location.search.includes('token=')) window.history.replaceState(null, '', window.location.pathname);
  return token;
}

type Params = Record<string, string | number>;

/** Builds an API path with query parameters.
 *  Example: `apiPath('node', { id: 'a b' })` is `/api/v1/node?id=a+b`. */
export function apiPath(endpoint: string, params: Params = {}): string {
  const s = new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)])).toString();
  return `/api/v1/${endpoint}${s ? `?${s}` : ''}`;
}

/** The API client for one session. */
export class Api {
  constructor(private readonly token: string) {}

  private get = (endpoint: string, params: Params) => fetch(apiPath(endpoint, params), { headers: { 'x-aldente-token': this.token } });

  private async json<T>(endpoint: string, params: Params): Promise<T> {
    const res = await this.get(endpoint, params);
    const env = (await res.json()) as Envelope<T>;
    if (!env.ok || env.data === null) throw new Error(env.error?.message ?? `request failed (${res.status})`);
    return env.data;
  }

  /** The busiest modules and the calls between them. */
  modules = () => this.json<Payload>('graph', { level: 'namespace', top: MAX_MODULES });
  /** A module's best-connected functions (at most 200) and the calls between
   *  them. The module itself comes back too when some are left out. */
  async functions(id: string): Promise<Payload> {
    const p = await this.json<Payload>('expand', { id });
    return { ...p, nodes: p.nodes.filter((n) => n.id !== id), truncated: p.nodes.some((n) => n.id === id) };
  }
  node = (id: string) => this.json<ShowResult>('node', { id });
  search = (q: string) => this.json<FindResult>('search', { q, limit: 50 });

  /** A function's source and the line it starts at. */
  async source(id: string): Promise<{ text: string; first: number }> {
    const res = await this.get('source', { id });
    if (!res.ok) throw new Error(`no source (${res.status})`);
    return { text: await res.text(), first: Number(res.headers.get('x-aldente-first-line') ?? '1') };
  }
}
