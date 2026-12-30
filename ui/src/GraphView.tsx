// The Sigma.js canvas. Repository strings reach it only as node labels,
// which Sigma draws on a canvas, never as HTML.

import { useEffect, useLayoutEffect, useRef } from 'react';
import Sigma from 'sigma';
import { drawLabelWithHalo } from './labelHalo';
import { LabelRoom } from './labelRoom';
import { moduleOf, type CanvasGraph, type EdgeAttrs, type NodeAttrs } from './model';
import { drawRings } from './rings';
import { zoomSizeRatio } from './zoomScale';

interface Props {
  graph: CanvasGraph;
  /** Changes whenever the graph does; a redraw follows. */
  version: number;
  /** The node or ring that stands out, a node with its calls. */
  marked: string | null;
  onSelect: (id: string) => void;
  onOpen: (id: string) => void;
}

/** Draws `graph`: click selects, double-click opens, and the marked
 *  node's calls stand out.
 *  Example: `<GraphView graph={g} version={1} marked={null} onSelect={…} onOpen={…} />`. */
export function GraphView({ graph, version, marked, onSelect, onOpen }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma<NodeAttrs, EdgeAttrs> | null>(null);
  const now = useRef({ marked, onSelect, onOpen });
  useLayoutEffect(() => {
    now.current = { marked, onSelect, onOpen };
  });

  useEffect(() => {
    if (!container.current) return;
    const room = new LabelRoom();
    const s = new Sigma<NodeAttrs, EdgeAttrs>(graph, container.current, {
      allowInvalidContainer: true,
      defaultEdgeType: 'arrow',
      labelRenderedSizeThreshold: 4,
      zoomToSizeRatioFunction: zoomSizeRatio,
      // A name that would cover another shows up when zoomed in.
      defaultDrawNodeLabel: (context, data, settings) => {
        context.font = `${settings.labelWeight} ${settings.labelSize}px ${settings.labelFont}`;
        const width = context.measureText(data.label ?? '').width;
        if (room.take(data.x + data.size + 3, data.y - settings.labelSize / 2, width, settings.labelSize)) drawLabelWithHalo(context, data, settings);
      },
      // Functions opened in place are there to be read; Sigma would hide most names.
      nodeReducer: (id, a) => ({ ...a, highlighted: id === now.current.marked, forceLabel: id !== moduleOf(id) && graph.getAttribute('rings').length > 0 }),
      edgeReducer: (key, a) => {
        const at = now.current.marked;
        return at !== null && graph.extremities(key).includes(at) ? { ...a, color: '#08519c', zIndex: 1 } : a;
      },
    });
    const under = s.createCanvas('rings', { beforeLayer: 'edges' });
    s.on('beforeRender', () => {
      room.clear();
      drawRings(s, graph, under, now.current.marked);
    });
    s.on('clickNode', ({ node }) => now.current.onSelect(node));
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
  }, [graph, version, marked]);

  const opened = graph
    .getAttribute('rings')
    .map((r) => r.id)
    .join(' ');
  return <div ref={container} className="canvas" data-testid="canvas" data-nodes={graph.order} data-edges={graph.size} data-marked={marked ?? undefined} data-opened={opened || undefined} />;
}
