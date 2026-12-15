// Node labels with a light outline, readable on top of edges.

import type { Attributes } from 'graphology-types';
import type { Settings } from 'sigma/settings';
import type { NodeDisplayData, PartialButFor } from 'sigma/types';

const HALO = '#ffffff';
const HALO_WIDTH = 3;

/** Sigma's `defaultDrawNodeLabel`, drawn the same way and in the same place
 *  as Sigma's own, but with a white outline stroked under the text first,
 *  so dark labels stay legible where edges cross them.
 *  Example: `shop.core` on a node at (10, 20) of size 5 is drawn at (18, 24). */
export function drawLabelWithHalo<N extends Attributes, E extends Attributes, G extends Attributes>(
  context: CanvasRenderingContext2D,
  data: PartialButFor<NodeDisplayData, 'x' | 'y' | 'size' | 'label' | 'color'>,
  settings: Settings<N, E, G>,
): void {
  if (!data.label) return;
  const size = settings.labelSize;
  const { attribute, color: fixed } = settings.labelColor as { attribute?: string; color?: string };
  const fromNode = attribute ? (data as Record<string, unknown>)[attribute] : undefined;
  const color = typeof fromNode === 'string' ? fromNode : (fixed ?? '#000');
  const x = data.x + data.size + 3;
  const y = data.y + size / 3;
  context.font = `${settings.labelWeight} ${size}px ${settings.labelFont}`;
  context.lineJoin = 'round';
  context.lineWidth = HALO_WIDTH;
  context.strokeStyle = HALO;
  context.strokeText(data.label, x, y);
  context.fillStyle = color;
  context.fillText(data.label, x, y);
}
