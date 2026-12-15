import { describe, expect, it } from 'vitest';
import { zoomSizeRatio } from './zoomScale';

// Sigma draws an item at size / zoomSizeRatio(camera ratio); ratio > 1 is
// zoomed out, ratio < 1 zoomed in.
describe('zoomSizeRatio', () => {
  it('zooming out shrinks items as before (Sigma default, square root)', () => {
    expect(10 / zoomSizeRatio(1)).toBe(10);
    expect(10 / zoomSizeRatio(4)).toBe(5);
  });

  it('zooming in keeps items at their fitted-view size on screen', () => {
    expect(10 / zoomSizeRatio(0.5)).toBe(10);
    expect(10 / zoomSizeRatio(0.01)).toBe(10);
  });
});
