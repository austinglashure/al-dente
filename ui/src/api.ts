// Talking to the local API. The session token comes from the URL the CLI
// opened (`/?token=…`); it is kept in sessionStorage, removed from the
// address bar, and sent as a header on every API call.

import type { Envelope, FindResult, Impact, Payload, ShowResult } from './types';

const TOKEN_KEY = 'aldente-token';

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

type Params = Record<string, string | number | string[]>;

/** Builds an API path with query parameters; a list gives one for each value.
 *  Example: `apiPath('node', { id: 'a b' })` is `/api/v1/node?id=a+b`. */
export function apiPath(endpoint: string, params: Params = {}): string {
  const s = new URLSearchParams(Object.entries(params).flatMap(([k, v]) => [v].flat().map((one) => [k, String(one)]))).toString();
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

  private readonly kept = new Map<string, Promise<Payload>>();

  /** Asks once: what is served does not change while the server runs. */
  private once(endpoint: string, params: Params): Promise<Payload> {
    const key = apiPath(endpoint, params);
    const kept = this.kept.get(key);
    if (kept) return kept;
    const asked = this.json<Payload>(endpoint, params);
    this.kept.set(key, asked);
    asked.catch(() => this.kept.delete(key));
    return asked;
  }

  /** The busiest modules and the calls between them. */
  modules = () => this.once('graph', {});
  /** The same with some modules replaced by their busiest functions. */
  unpacked = (open: string[]) => this.once('graph', { open });
  /** A module's busiest functions and the calls between them. */
  functions = (id: string) => this.once('expand', { id });
  node = (id: string) => this.json<ShowResult>('node', { id });
  impact = (id: string) => this.json<Impact>('impact', { id });
  search = (q: string) => this.json<FindResult>('search', { q, limit: 50 });

  /** A function's source, or a module's whole file, and the line it starts at. */
  async source(id: string): Promise<{ text: string; first: number }> {
    const res = await this.get('source', { id });
    if (!res.ok) throw new Error(`no source (${res.status})`);
    return { text: await res.text(), first: Number(res.headers.get('x-aldente-first-line') ?? '1') };
  }
}
