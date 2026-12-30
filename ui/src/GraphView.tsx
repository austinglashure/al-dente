// The Sigma.js canvas. Repository strings reach it only as node labels,
// which Sigma draws on a canvas, never as HTML.

import { useEffect, useLayoutEffect, useRef } from 'react';
import Sigma from 'sigma';
import { drawLabelWithHalo } from './labelHalo';
import { LabelRoom } from './labelRoom';
import { moduleOf, type CanvasGraph, type EdgeAttrs, type NodeAttrs } from './model';
import { FADED_LINE, lineColor, type Look } from './look';
import { drawHalos, drawRings } from './under';
import { zoomSizeRatio } from './zoomScale';

interface Props extends Look {
  graph: CanvasGraph;
  /** Changes whenever the graph does; a redraw follows. */
  version: number;
  /** Null for a click on nothing. */
  onSelect: (id: string | null) => void;
  onOpen: (id: string) => void;
}

const FADED_NODE = '#e4e4e4';

/** Draws `graph`: click selects, double-click opens. The lines of what is
 *  marked are darker, and what is not in the light fades.
 *  Example: `<GraphView graph={g} version={1} marked={null} light={null} onSelect={…} onOpen={…} />`. */
export function GraphView({ graph, version, marked, light, onSelect, onOpen }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma<NodeAttrs, EdgeAttrs> | null>(null);
  const now = useRef({ marked, light, onSelect, onOpen });
  useLayoutEffect(() => {
    now.current = { marked, light, onSelect, onOpen };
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
        return { ...a, color: look.light?.fills.get(id) ?? a.color, highlighted: id === look.marked, forceLabel: inPlace || look.light !== null, zIndex: 1 };
      },
      edgeReducer: (key, a) => {
        const color = lineColor(now.current, key, graph.extremities(key));
        return { ...a, color: color ?? a.color, zIndex: color === undefined || color === FADED_LINE ? 0 : 1 };
      },
    });
    const rings = s.createCanvas('rings', { beforeLayer: 'edges' });
    const halos = s.createCanvas('halos', { beforeLayer: 'nodes' });
    s.on('beforeRender', () => {
      room.clear();
      const look = now.current;
      drawRings(s, graph, rings, look, (id) => isFaded(look, id));
      drawHalos(s, graph, halos, look.light);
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
  }, [graph, version, marked, light]);

  const list = (ids: Iterable<string>) => [...ids].join(' ') || undefined;
  return (
    <div
      ref={container}
      className="canvas"
      data-testid="canvas"
      data-nodes={graph.order}
      data-edges={graph.size}
      data-ring-calls={graph.getAttribute('rings').reduce((sum, r) => sum + (r.calls?.length ?? 0), 0)}
      data-marked={marked ?? undefined}
      data-opened={list(graph.getAttribute('rings').map((r) => r.id))}
      data-lit={list(light?.lit ?? [])}
      data-faded={graph.filterNodes((id) => isFaded({ marked, light }, id)).length}
    />
  );
}

/** Whether something is out of the light; never what is marked. */
function isFaded({ marked, light }: Look, id: string): boolean {
  return light !== null && id !== marked && !light.lit.has(id);
}
