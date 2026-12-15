import { describe, expect, it } from 'vitest';
import { drawLabelWithHalo } from './labelHalo';

/** A canvas context that records what is drawn and the style at that moment. */
function recorder() {
  const calls: { op: string; text: string; x: number; y: number; stroke: string; fill: string; width: number }[] = [];
  const ctx = {
    strokeStyle: '',
    fillStyle: '',
    lineWidth: 1,
    lineJoin: 'miter',
    font: '',
    strokeText(text: string, x: number, y: number) {
      calls.push({ op: 'stroke', text, x, y, stroke: String(this.strokeStyle), fill: String(this.fillStyle), width: this.lineWidth });
    },
    fillText(text: string, x: number, y: number) {
      calls.push({ op: 'fill', text, x, y, stroke: String(this.strokeStyle), fill: String(this.fillStyle), width: this.lineWidth });
    },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

const settings = { labelSize: 12, labelFont: 'Arial', labelWeight: 'normal', labelColor: { color: '#000' } };

describe('drawLabelWithHalo', () => {
  it('draws a white outline under the dark text, at the same place', () => {
    const { ctx, calls } = recorder();
    drawLabelWithHalo(ctx, { x: 10, y: 20, size: 5, label: 'shop.core', color: '#f00' }, settings as never);
    expect(calls.map((c) => c.op)).toEqual(['stroke', 'fill']);
    const [halo, text] = calls;
    expect(halo?.stroke).toBe('#ffffff');
    expect(halo?.width).toBeGreaterThanOrEqual(3);
    expect(text?.fill).toBe('#000');
    expect([halo?.x, halo?.y]).toEqual([text?.x, text?.y]);
    expect([text?.x, text?.y]).toEqual([10 + 5 + 3, 20 + 12 / 3]); // where Sigma puts labels
  });

  it('draws nothing without a label', () => {
    const { ctx, calls } = recorder();
    drawLabelWithHalo(ctx, { x: 0, y: 0, size: 5, label: '', color: '#f00' }, settings as never);
    expect(calls).toEqual([]);
  });
});
