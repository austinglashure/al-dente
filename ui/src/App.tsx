// The GUI: a map of modules, a module's functions, search, and details of
// what is selected. It shows what Leña's graph holds and nothing more (D17).

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Api, initToken } from './api';
import { Details, type Selected } from './Details';
import { GraphView } from './GraphView';
import { layout } from './layout';
import { fill, isModule, moduleOf, newGraph } from './model';
import type { GNode, Payload } from './types';

/** The app. */
export function App() {
  const api = useMemo(() => new Api(initToken()), []);
  const graph = useMemo(() => newGraph(), []);
  const [version, setVersion] = useState(0);
  const [shown, setShown] = useState<Payload>({ nodes: [], edges: [], truncated: false });
  /** The open module, or null on the map of all modules. */
  const [module, setModule] = useState<string | null>(null);
  const [selected, setSelected] = useState<Selected | null>(null);
  const [query, setQuery] = useState('');
  const [found, setFound] = useState<GNode[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const fail = useCallback((e: unknown) => setError(e instanceof Error ? e.message : String(e)), []);
  // Answers can arrive out of order; only the latest request of a kind counts.
  const latest = useRef({ canvas: 0, details: 0, search: 0 });

  /** Shows a module's functions, or the map of modules. */
  const open = useCallback(
    async (id: string | null) => {
      const turn = ++latest.current.canvas;
      try {
        const payload = await (id === null ? api.modules() : api.functions(id));
        if (turn !== latest.current.canvas) return;
        fill(graph, payload);
        setShown(payload);
        setModule(id);
        setError(null);
        setVersion((v) => v + 1);
        layout(graph, () => setVersion((v) => v + 1));
      } catch (e) {
        fail(e);
      }
    },
    [api, graph, fail],
  );

  const select = useCallback(
    async (id: string) => {
      const turn = ++latest.current.details;
      // Decided now: by the time the answer is here, a double-click may have
      // opened the module this was a click on.
      const elsewhere = !graph.hasNode(id);
      try {
        const d = await api.node(id);
        // A definition without readable source is still worth showing.
        const source = isModule(d.node) ? null : await api.source(id).catch(() => null);
        if (turn !== latest.current.details) return;
        setSelected({ ...d, source });
        setError(null);
        if (elsewhere) await open(isModule(d.node) ? null : moduleOf(id));
      } catch (e) {
        fail(e);
      }
    },
    [api, graph, open, fail],
  );

  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void open(null);
  }, [open]);

  const search = (q: string) => {
    setQuery(q);
    const turn = ++latest.current.search;
    if (q.trim() === '') return setFound(null);
    api
      .search(q)
      .then((r) => {
        if (turn === latest.current.search) setFound(r.matches.filter((n) => isModule(n) || n.kind === 'symbol'));
      })
      .catch(fail);
  };

  const listed = found ?? shown.nodes.filter((n) => graph.hasNode(n.id)).sort((a, b) => a.name.localeCompare(b.name));
  const what = module === null ? 'modules' : 'functions';
  return (
    <div className="app">
      <aside className="left">
        <input type="search" placeholder="Search functions and modules" aria-label="Search" value={query} onChange={(e) => search(e.target.value)} />
        <h3>{found ? `Found (${found.length})` : `${what} (${listed.length})`}</h3>
        <ul data-testid="list">
          {listed.map((n) => (
            <li key={n.id} className={n.id === selected?.node.id ? 'selected' : ''}>
              <button type="button" data-node-id={n.id} title={n.id} onClick={() => void select(n.id)} onDoubleClick={() => isModule(n) && void open(n.id)}>
                {n.name}
              </button>
            </li>
          ))}
        </ul>
      </aside>
      <main>
        <nav>
          <button type="button" onClick={() => void open(null)}>
            All modules
          </button>
          {module !== null && <span data-testid="open-module"> › {module.slice(module.indexOf('//') + 2)}</span>}
          {shown.truncated && <span className="muted"> Showing the {graph.order} busiest {what}; search finds the rest.</span>}
          {error && (
            <span className="error" role="alert">
              {error}
            </span>
          )}
        </nav>
        <GraphView graph={graph} version={version} selected={selected?.node.id ?? null} onSelect={(id) => void select(id)} onOpen={(id) => id === moduleOf(id) && void open(id)} />
      </main>
      <aside className="right">
        {selected ? (
          <Details d={selected} onSelect={(id) => void select(id)} onOpen={(id) => void open(id)} />
        ) : (
          <p className="muted">Click a module or function to see its callers, callees and source. Double-click a module to see its functions.</p>
        )}
        <p className="muted">Indexed by Leña, which matches most calls by name. Calls it has no definition for, such as library calls, are not shown.</p>
      </aside>
    </div>
  );
}
