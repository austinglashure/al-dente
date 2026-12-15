import { describe, expect, it } from 'vitest';
import { arrowHead } from './arrowHead';

// Camera ratio > 1 is zoomed out, < 1 zoomed in.
describe('arrowHead', () => {
  it('is larger than Sigma’s default (2.5 long, 2 wide per unit of line width)', () => {
    const fitted = arrowHead(1);
    expect(fitted.length).toBeGreaterThan(2.5);
    expect(fitted.wideness).toBeGreaterThan(2);
    expect(arrowHead(8)).toEqual(fitted);
  });
  it('grows slightly when zooming in, in steps, up to a cap', () => {
    const fitted = arrowHead(1);
    const in4 = arrowHead(0.25);
    expect(in4.length).toBeGreaterThan(fitted.length);
    expect(in4.length).toBeLessThan(fitted.length * 1.5);
    expect(arrowHead(0.24)).toEqual(arrowHead(0.25)); // same step, no program swap
    expect(arrowHead(1e-6).length).toBeLessThanOrEqual(fitted.length * 1.75);
  });
});
