// The GUI: a map of modules, a module's functions, search, and details of
// what is selected. It shows what Leña's graph holds and nothing more (D17).

import { useCallback, useMemo, useRef, useState, type CSSProperties } from 'react';
import { Api, initToken } from './api';
import { Details, type Selected } from './Details';
import { GraphView } from './GraphView';
import { layout } from './layout';
import { fill, markFor, moduleOf, newGraph, positions, type Positions } from './model';
import { FolderRows, NodeRow, type Outline } from './NodeList';
import { Border, usePanels } from './panels';
import { foldersOf, tree } from './tree';
import type { GNode, Payload } from './types';
import { openIn, selectIn, useViewHistory, type View } from './viewHistory';

/** Search results are already where the reader is looking. */
const ignore = () => undefined;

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
  /** The modules in the tree on the left. */
  const [modules, setModules] = useState<Outline>({ nodes: [], truncated: false });
  /** What is open in the tree: folders by path, modules by ID. */
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  /** The functions of modules opened so far. */
  const [outlines, setOutlines] = useState<ReadonlyMap<string, Outline>>(new Map());
  const [error, setError] = useState<string | null>(null);
  const fail = useCallback((e: unknown) => setError(e instanceof Error ? e.message : String(e)), []);
  // Answers can arrive out of order; only the latest request of a kind counts.
  const latest = useRef({ canvas: 0, details: 0, search: 0 });

  /** The module asked for last; undefined if there was none or it failed. */
  const asked = useRef<string | null | undefined>(undefined);
  /** Finished layouts, so going back finds everything where it was. */
  const settled = useRef(new Map<string | null, Positions>());

  /** Shows a module's functions, or the map of modules, unless it is there already. */
  const showCanvas = useCallback(
    async (id: string | null) => {
      if (asked.current === id) return;
      asked.current = id;
      const turn = ++latest.current.canvas;
      try {
        const payload = await (id === null ? api.modules() : api.functions(id));
        if (turn !== latest.current.canvas) return;
        const at = settled.current.get(id);
        fill(graph, payload, at);
        setShown(payload);
        setModule(id);
        setVersion((v) => v + 1);
        if (at) return;
        layout(graph, () => {
          if (turn === latest.current.canvas) settled.current.set(id, positions(graph));
          setVersion((v) => v + 1);
        });
      } catch (e) {
        if (turn !== latest.current.canvas) return;
        asked.current = undefined;
        fail(e);
      }
    },
    [api, graph, fail],
  );

  const showDetails = useCallback(
    async (id: string | null) => {
      const turn = ++latest.current.details;
      if (id === null) return setSelected(null);
      try {
        const d = await api.node(id);
        // A node without readable source is still worth showing.
        const source = await api.source(id).catch(() => null);
        if (turn !== latest.current.details) return;
        setSelected({ ...d, source });
        const above = foldersOf(d.node.loc?.file ?? '');
        setOpened((open) => new Set([...open, ...above]));
      } catch (e) {
        if (turn === latest.current.details) fail(e);
      }
    },
    [api, fail],
  );

  /** Lists a module's functions under it in the tree. */
  const openModule = useCallback(
    async (id: string) => {
      try {
        const outline = await api.functions(id);
        setOutlines((all) => new Map(all).set(id, outline));
        setOpened((open) => new Set(open).add(id));
      } catch (e) {
        fail(e);
      }
    },
    [api, fail],
  );

  /** The selected node until the tree has scrolled to it. */
  const scrollTo = useRef<string | null>(null);
  const onSelectedShown = useCallback((id: string, row: Element) => {
    const list = row.closest('.tree');
    if (scrollTo.current !== id || !list) return;
    scrollTo.current = null;
    // Not `scrollIntoView`: on a phone that would scroll the page too.
    const [at, box] = [row.getBoundingClientRect(), list.getBoundingClientRect()];
    if (at.top < box.top || at.bottom > box.bottom) list.scrollTop += at.top - box.top - box.height / 3;
  }, []);

  const show = useCallback(
    (view: View) => {
      setError(null);
      scrollTo.current = view.selected;
      api
        .modules()
        .then(setModules)
        .catch(fail);
      const inside = view.selected === null ? null : moduleOf(view.selected);
      if (view.module !== null) void openModule(view.module);
      else if (inside !== null && inside !== view.selected) void openModule(inside);
      void showCanvas(view.module);
      void showDetails(view.selected);
    },
    [api, fail, openModule, showCanvas, showDetails],
  );
  const { go, undo, redo, canUndo, canRedo, moved } = useViewHistory(show);
  const open = (id: string | null) => go((view) => openIn(view, id));
  const select = (id: string) => go((view) => selectIn(view, id));

  const search = (q: string) => {
    setQuery(q);
    const turn = ++latest.current.search;
    if (q.trim() === '') return setFound(null);
    api
      .search(q)
      .then((r) => {
        if (turn === latest.current.search) setFound(r.matches);
      })
      .catch(fail);
  };

  const { widths, setWidth } = usePanels();
  const toggle = (key: string) =>
    setOpened((open) => {
      const next = new Set(open);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  const toggleModule = (id: string) => (opened.has(id) ? toggle(id) : void openModule(id));
  const root = useMemo(() => tree(modules.nodes), [modules]);
  const actions = { selected: selected?.node.id ?? null, onSelect: select, onOpen: (n: GNode) => open(moduleOf(n.id)) };
  const what = module === null ? 'modules' : 'functions';
  return (
    <div className="app" style={{ '--left': `${widths.left}px`, '--right': `${widths.right}px` } as CSSProperties}>
      <aside className="left">
        <input type="search" placeholder="Search functions and modules" aria-label="Search" value={query} onChange={(e) => search(e.target.value)} />
        <h3>{found ? `Found (${found.length})` : `modules (${modules.truncated ? 'the busiest ' : ''}${modules.nodes.length})`}</h3>
        <ul className="tree" data-testid="list">
          {found ? (
            found.map((n) => <NodeRow key={n.id} node={n} label={n.name} {...actions} onSelectedShown={ignore} />)
          ) : (
            <FolderRows folder={root} open={opened} outlines={outlines} onToggle={toggle} onToggleModule={toggleModule} {...actions} onSelectedShown={onSelectedShown} />
          )}
        </ul>
      </aside>
      <main>
        <Border side="left" label="Resize the list" onResize={(w) => setWidth('left', w)} />
        <Border side="right" label="Resize the details" onResize={(w) => setWidth('right', w)} />
        <nav>
          <span className="steps">
            <button type="button" className="button" disabled={!canUndo} title="Undo (Ctrl+Z, or the browser's back)" onClick={undo}>
              {moved?.by === -1 && <span key={moved.n} className="flash" />}
              <span aria-hidden="true">←</span> Undo
            </button>
            <button type="button" className="button" disabled={!canRedo} title="Redo (Ctrl+Shift+Z, or the browser's forward)" onClick={redo}>
              {moved?.by === 1 && <span key={moved.n} className="flash" />}
              Redo <span aria-hidden="true">→</span>
            </button>
          </span>
          <button type="button" className="button" onClick={() => open(null)}>
            All modules
          </button>
          {module !== null && <span data-testid="open-module"> › {module.slice(module.indexOf(':') + 1)}</span>}
          {shown.truncated && <span className="muted"> Showing the {graph.order} busiest {what}; search finds the rest.</span>}
          {error && (
            <span className="error" role="alert">
              {error}
            </span>
          )}
        </nav>
        <GraphView graph={graph} version={version} marked={markFor(graph, selected?.node.id ?? null)} onSelect={select} onOpen={(id) => open(moduleOf(id))} />
      </main>
      <aside className="right">
        {selected ? (
          <Details d={selected} openModule={module} onSelect={select} onOpen={open} />
        ) : (
          <p className="muted">Click a module or function to see its callers, callees and source. Double-click it to see its module on the map.</p>
        )}
      </aside>
    </div>
  );
}
