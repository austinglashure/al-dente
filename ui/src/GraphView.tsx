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
  /** What stays, with callers and callees told apart, when the rest fades; null if nothing fades. */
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
const MARKED_LINE = '#08519c';
const LINES = { in: CALLER, out: CALLEE, within: CALLEE };

/** Draws `graph`: click selects, double-click opens. The lines of what is
 *  marked are darker, and what is out of focus fades.
 *  Example: `<GraphView graph={g} version={1} marked={null} focus={null} onSelect={…} onOpen={…} />`. */
export function GraphView({ graph, version, marked, focus, onSelect, onOpen }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma<NodeAttrs, EdgeAttrs> | null>(null);
  const now = useRef({ marked, focus, onSelect, onOpen });
  useLayoutEffect(() => {
    now.current = { marked, focus, onSelect, onOpen };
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
        return { ...a, highlighted: id === look.marked, forceLabel: inPlace || look.focus !== null, zIndex: 1 };
      },
      edgeReducer: (key, a) => {
        const { marked, focus } = now.current;
        if (focus) {
          const way = focus.lines.get(key);
          return way ? { ...a, color: LINES[way], zIndex: 1 } : { ...a, color: FADED_LINE, zIndex: 0 };
        }
        return marked !== null && graph.extremities(key).includes(marked) ? { ...a, color: MARKED_LINE, zIndex: 1 } : { ...a, zIndex: 0 };
      },
    });
    const rings = s.createCanvas('rings', { beforeLayer: 'edges' });
    const halos = s.createCanvas('halos', { beforeLayer: 'nodes' });
    s.on('beforeRender', () => {
      room.clear();
      const look = now.current;
      drawRings(s, graph, rings, look.marked, (id) => isFaded(look, id));
      drawHalos(s, graph, halos, look.focus);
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
  }, [graph, version, marked, focus]);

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
      data-callers={list(focus?.callers ?? [])}
      data-callees={list(focus?.callees ?? [])}
      data-faded={graph.filterNodes((id) => isFaded({ marked, focus }, id)).length}
    />
  );
}

/** Whether something is out of focus; never what is marked. */
function isFaded({ marked, focus }: Look, id: string): boolean {
  return focus !== null && id !== marked && !includes(focus, id);
}
