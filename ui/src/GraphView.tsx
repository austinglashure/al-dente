// The Sigma.js canvas. Repository strings reach it only as node labels,
// which Sigma draws on a canvas, never as HTML.

import { useEffect, useLayoutEffect, useRef } from 'react';
import Sigma from 'sigma';
import { drawLabelWithHalo } from './labelHalo';
import { LabelRoom } from './labelRoom';
import { moduleOf, type CanvasGraph, type EdgeAttrs, type NodeAttrs } from './model';
import { includes, type Reach } from './reach';
import { CALLEE, CALLER, drawHalos, drawRings } from './under';
import { zoomSizeRatio } from './zoomScale';

interface Look {
  /** The node or ring that stands out. */
  marked: string | null;
  /** What is highlighted around it. */
  near: Reach;
  /** What stays when the rest fades; null if nothing fades. */
  focus: Reach | null;
}

interface Props extends Look {
  graph: CanvasGraph;
  /** Changes whenever the graph does; a redraw follows. */
  version: number;
  /** Null for a click on nothing. */
  onSelect: (id: string | null) => void;
  onOpen: (id: string) => void;
}

const FADED_NODE = '#e4e4e4';
const FADED_LINE = '#f2f2f2';
const LINES = { in: CALLER, out: CALLEE, within: CALLEE };

/** Draws `graph`: click selects, double-click opens. Callers and callees of
 *  what is marked are highlighted, and what is out of focus fades.
 *  Example: `<GraphView graph={g} version={1} marked={null} near={reach(g, null)} focus={null} onSelect={…} onOpen={…} />`. */
export function GraphView({ graph, version, marked, near, focus, onSelect, onOpen }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma<NodeAttrs, EdgeAttrs> | null>(null);
  const now = useRef({ marked, near, focus, onSelect, onOpen });
  useLayoutEffect(() => {
    now.current = { marked, near, focus, onSelect, onOpen };
  });

  useEffect(() => {
    if (!container.current) return;
    const room = new LabelRoom();
    const s = new Sigma<NodeAttrs, EdgeAttrs>(graph, container.current, {
      allowInvalidContainer: true,
      defaultEdgeType: 'arrow',
      labelRenderedSizeThreshold: 4,
      zIndex: true,
      zoomToSizeRatioFunction: zoomSizeRatio,
      // A name that would cover another shows up when zoomed in.
      defaultDrawNodeLabel: (context, data, settings) => {
        context.font = `${settings.labelWeight} ${settings.labelSize}px ${settings.labelFont}`;
        const width = context.measureText(data.label ?? '').width;
        if (room.take(data.x + data.size + 3, data.y - settings.labelSize / 2, width, settings.labelSize)) drawLabelWithHalo(context, data, settings);
      },
      nodeReducer: (id, a) => {
        const look = now.current;
        if (isFaded(look, id)) return { ...a, color: FADED_NODE, label: '', zIndex: 0 };
        // Functions opened in place are there to be read; Sigma would hide most names.
        const inPlace = id !== moduleOf(id) && graph.getAttribute('rings').length > 0;
        return { ...a, highlighted: id === look.marked, forceLabel: inPlace || includes(look.near, id) || look.focus !== null, zIndex: 1 };
      },
      edgeReducer: (key, a) => {
        const { near, focus } = now.current;
        const way = near.lines.get(key);
        if (way) return { ...a, color: LINES[way], zIndex: 2 };
        return focus && !focus.lines.has(key) ? { ...a, color: FADED_LINE, zIndex: 0 } : { ...a, zIndex: 1 };
      },
    });
    const rings = s.createCanvas('rings', { beforeLayer: 'edges' });
    const halos = s.createCanvas('halos', { beforeLayer: 'nodes' });
    s.on('beforeRender', () => {
      room.clear();
      const look = now.current;
      drawRings(s, graph, rings, look.marked, (id) => isFaded(look, id));
      drawHalos(s, graph, halos, look.near);
    });
    s.on('clickNode', ({ node }) => now.current.onSelect(node));
    s.on('clickStage', () => now.current.onSelect(null));
    s.on('doubleClickNode', (e) => {
      e.preventSigmaDefault();
      now.current.onOpen(e.node);
    });
    sigma.current = s;
    // Sigma only watches the window. Drawing at once avoids a flicker.
    const resize = new ResizeObserver(() => s.refresh({ partialGraph: {} }));
    resize.observe(container.current);
    return () => {
      resize.disconnect();
      s.kill();
      sigma.current = null;
    };
  }, [graph]);

  useEffect(() => {
    sigma.current?.setCustomBBox(graph.getAttribute('frame'));
    sigma.current?.refresh();
  }, [graph, version, marked, near, focus]);

  const list = (ids: Iterable<string>) => [...ids].join(' ') || undefined;
  return (
    <div
      ref={container}
      className="canvas"
      data-testid="canvas"
      data-nodes={graph.order}
      data-edges={graph.size}
      data-marked={marked ?? undefined}
      data-opened={list(graph.getAttribute('rings').map((r) => r.id))}
      data-callers={list(near.callers)}
      data-callees={list(near.callees)}
      data-faded={graph.filterNodes((id) => isFaded({ marked, near, focus }, id)).length}
    />
  );
}

/** Whether something is out of focus and not highlighted either. */
function isFaded({ near, focus }: Look, id: string): boolean {
  return focus !== null && !includes(focus, id) && !includes(near, id);
}
