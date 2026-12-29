// The Sigma.js canvas. Repository strings reach it only as node labels,
// which Sigma draws on a canvas, never as HTML.

import { useEffect, useLayoutEffect, useRef } from 'react';
import Sigma from 'sigma';
import { drawLabelWithHalo } from './labelHalo';
import type { CanvasGraph, EdgeAttrs, NodeAttrs } from './model';
import { zoomSizeRatio } from './zoomScale';

interface Props {
  graph: CanvasGraph;
  /** Changes whenever the graph does; a redraw follows. */
  version: number;
  selected: string | null;
  onSelect: (id: string) => void;
  onOpen: (id: string) => void;
}

/** Draws `graph`: click selects, double-click opens, and the selection's
 *  calls stand out.
 *  Example: `<GraphView graph={g} version={1} selected={null} onSelect={…} onOpen={…} />`. */
export function GraphView({ graph, version, selected, onSelect, onOpen }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma<NodeAttrs, EdgeAttrs> | null>(null);
  const now = useRef({ selected, onSelect, onOpen });
  useLayoutEffect(() => {
    now.current = { selected, onSelect, onOpen };
  });

  useEffect(() => {
    if (!container.current) return;
    const s = new Sigma<NodeAttrs, EdgeAttrs>(graph, container.current, {
      allowInvalidContainer: true,
      defaultEdgeType: 'arrow',
      labelRenderedSizeThreshold: 4,
      zoomToSizeRatioFunction: zoomSizeRatio,
      defaultDrawNodeLabel: drawLabelWithHalo,
      nodeReducer: (id, a) => ({ ...a, highlighted: id === now.current.selected }),
      edgeReducer: (key, a) => {
        const at = now.current.selected;
        return at !== null && graph.extremities(key).includes(at) ? { ...a, color: '#08519c', zIndex: 1 } : a;
      },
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
    sigma.current?.refresh();
  }, [version, selected]);

  return <div ref={container} className="canvas" data-testid="canvas" data-nodes={graph.order} data-edges={graph.size} />;
}
