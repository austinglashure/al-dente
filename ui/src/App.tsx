// The GUI: a map of modules, a module's functions, search, and details of
// what is selected. It shows what Leña's graph holds and nothing more (D17).

import { useCallback, useMemo, useRef, useState, type CSSProperties } from 'react';
import { Api, initToken } from './api';
import { Details, type Selected } from './Details';
import { GraphView } from './GraphView';
import { glide } from './glide';
import { layout } from './layout';
import { fill, markFor, moduleOf, newGraph, type Positions } from './model';
import { ImpactList } from './ImpactList';
import { FolderRows, NodeRow, type Outline } from './NodeList';
import { Border, usePanels } from './panels';
import { startingAt, withRings, type Scene } from './scene';
import { onImpact, onReach } from './spotlight';
import { functionsIn, nodeFor, withTopLevel } from './topLevel';
import { foldersOf, tree } from './tree';
import type { GNode, Impact, Payload, ShowResult } from './types';
import { boxOf } from './unpack';
import { focusIn, impactIn, openIn, placeIn, selectIn, useViewHistory, type View } from './viewHistory';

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
  /** The modules opened in place on the map. */
  const [unpacked, setUnpacked] = useState<string[]>([]);
  const [selected, setSelected] = useState<Selected | null>(null);
  const [focus, setFocus] = useState<ShowResult | null>(null);
  const [impact, setImpact] = useState<Impact | null>(null);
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
  const latest = useRef({ canvas: 0, details: 0, focus: 0, search: 0 });

  /** The canvas asked for last; undefined if there was none or it failed. */
  const asked = useRef<string | undefined>(undefined);
  /** Layouts by module (null for the map), so going back finds everything where it was. */
  const layouts = useRef(new Map<string | null, Promise<Positions>>());
  const laidOut = useCallback((id: string | null, payload: Payload) => {
    const kept = layouts.current.get(id);
    if (kept) return kept;
    const at = layout(payload);
    layouts.current.set(id, at);
    at.catch(() => layouts.current.delete(id));
    return at;
  }, []);

  /** What to draw for a view, and where. */
  const arrange = useCallback(
    async ({ module, unpacked }: View): Promise<Scene> => {
      if (module !== null) {
        const payload = withTopLevel(await api.functions(module), [module]);
        return { payload, at: await laidOut(module, payload), rings: [], frame: null };
      }
      const all = await api.modules();
      const base = await laidOut(null, all);
      if (unpacked.length === 0) return { payload: all, at: base, rings: [], frame: boxOf(base) };
      const [map, opened] = await Promise.all([api.unpacked(unpacked), Promise.all(unpacked.map((id) => api.node(id)))]);
      const payload = withTopLevel(map, unpacked);
      return { payload, ...withRings(base, payload, opened.map((o) => o.node)), frame: boxOf(base) };
    },
    [api, laidOut],
  );

  /** Whether the map of modules is on the canvas, not one module or nothing. */
  const onMap = useRef(false);
  const stopGliding = useRef<() => void>(() => undefined);

  /** Shows a module's functions, or the map of modules, unless it is there already. */
  const showCanvas = useCallback(
    async (view: View) => {
      const key = JSON.stringify([view.module, view.module === null && view.unpacked]);
      if (asked.current === key) return;
      asked.current = key;
      const turn = ++latest.current.canvas;
      try {
        const { payload, at, rings, frame } = await arrange(view);
        if (turn !== latest.current.canvas) return;
        stopGliding.current();
        const glides = onMap.current && view.module === null;
        const were = graph.getAttribute('rings');
        const start = glides ? startingAt(graph, at) : at;
        fill(graph, payload, start);
        graph.replaceAttributes({ rings: glides ? were.filter((w) => rings.some((r) => r.id === w.id)) : rings, frame });
        if (glides) stopGliding.current = glide(graph, at, rings);
        onMap.current = view.module === null;
        setShown(payload);
        setModule(view.module);
        setUnpacked(view.module === null ? view.unpacked : []);
        setVersion((v) => v + 1);
      } catch (e) {
        if (turn !== latest.current.canvas) return;
        asked.current = undefined;
        fail(e);
      }
    },
    [arrange, graph, fail],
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

  const showLight = useCallback(
    async ({ focus, impact }: View) => {
      const turn = ++latest.current.focus;
      try {
        const [near, all] = await Promise.all([focus === null ? null : api.node(focus), impact === null ? null : api.impact(impact)]);
        if (turn !== latest.current.focus) return;
        setFocus(near);
        setImpact(all);
      } catch (e) {
        if (turn === latest.current.focus) fail(e);
      }
    },
    [api, fail],
  );

  /** Lists a module's functions under it in the tree. */
  const openModule = useCallback(
    async (id: string) => {
      try {
        const outline = await api.functions(id);
        setOutlines((all) => new Map(all).set(id, { ...outline, nodes: functionsIn(outline) }));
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
      void showCanvas(view);
      void showDetails(view.selected);
      void showLight(view);
    },
    [api, fail, openModule, showCanvas, showDetails, showLight],
  );
  const { go, undo, redo, canUndo, canRedo, moved } = useViewHistory(show);
  const open = (id: string | null) => go((view) => openIn(view, id));
  const place = (id: string, opened: boolean) => go((view) => placeIn(view, id, opened));
  const focusOn = (id: string | null) => go((view) => focusIn(view, id));
  const impactOf = (id: string | null) => go((view) => impactIn(view, id));
  const select = (id: string | null) => go((view) => selectIn(view, id));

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
  // `version` stands for what is in `graph`, which changes in place.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const light = useMemo(() => onReach(graph, focus) ?? onImpact(graph, impact), [graph, version, focus, impact]);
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
              Undo
            </button>
            <button type="button" className="button" disabled={!canRedo} title="Redo (Ctrl+Shift+Z, or the browser's forward)" onClick={redo}>
              {moved?.by === 1 && <span key={moved.n} className="flash" />}
              Redo
            </button>
          </span>
          <button type="button" className="button" onClick={() => open(null)}>
            All modules
          </button>
          {module !== null && <span data-testid="open-module"> › {module.slice(module.indexOf(':') + 1)}</span>}
          {focus && (
            <button type="button" className="button" onClick={() => focusOn(null)}>
              Stop focusing on {focus.node.name}
            </button>
          )}
          {impact && (
            <button type="button" className="button" onClick={() => impactOf(null)}>
              Stop showing the impact of {impact.node.name}
            </button>
          )}
          {shown.truncated && <span className="muted"> Showing the {module === null ? modules.nodes.length : functionsIn(shown).length} busiest {what}; search finds the rest.</span>}
          {error && (
            <span className="error" role="alert">
              {error}
            </span>
          )}
        </nav>
        <GraphView graph={graph} version={version} marked={markFor(graph, selected?.node.id ?? null)}
          light={light}
          onSelect={(id) => select(id === null ? null : nodeFor(id))} onOpen={(id) => open(moduleOf(id))} />
      </main>
      <aside className="right">
        {selected ? (
          <Details
            d={selected}
            openModule={module}
            inPlace={unpacked.includes(moduleOf(selected.node.id))}
            onMap={graph.hasNode(selected.node.id)}
            onSelect={select}
            onOpen={open}
            onPlace={place}
            focused={focus?.node.id === selected.node.id}
            onFocus={focusOn}
            impact={impact}
            onImpact={impactOf}
          />
        ) : impact ? (
          <ImpactList impact={impact} selected={null} onSelect={select} />
        ) : (
          <p className="muted">Click a module or function to see its callers, callees and source. Double-click it to see its module on the map.</p>
        )}
      </aside>
    </div>
  );
}
