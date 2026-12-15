// Sliders for node size and line width, under the overlay controls.

import { DEFAULT_SIZES, MAX_SCALE, MIN_SCALE, type SizePrefs } from './sizePrefs';

interface Props {
  sizes: SizePrefs;
  onSizes: (s: SizePrefs) => void;
}

/** The Display section of the left panel.
 *  Example: `<SizeControls sizes={{node: 1, edge: 1}} onSizes={setSizes} />`. */
export function SizeControls({ sizes, onSizes }: Props) {
  const slider = (testId: string, label: string, key: keyof SizePrefs) => (
    <label title={`Multiplies every ${key === 'node' ? 'node' : 'line'} on the canvas; remembered in this browser`}>
      {label}{' '}
      <input
        type="range"
        data-testid={testId}
        min={MIN_SCALE}
        max={MAX_SCALE}
        step={0.25}
        value={sizes[key]}
        onChange={(e) => onSizes({ ...sizes, [key]: Number(e.target.value) })}
      />{' '}
      ×{sizes[key]}
    </label>
  );
  return (
    <fieldset className="legend sizes" data-testid="sizes">
      <legend>Display</legend>
      {slider('node-scale', 'Node size', 'node')}
      {slider('edge-scale', 'Line width', 'edge')}
      <button type="button" className="small" data-testid="sizes-reset" onClick={() => onSizes(DEFAULT_SIZES)}>
        Reset
      </button>
    </fieldset>
  );
}
