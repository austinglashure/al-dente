// Workspaces saved by name in this browser. Out of the UI for now (Austin,
// 2026-12-01): nothing renders this, but it and `useWorkspace`'s save, load
// and remove stay so saving can come back. Undo and redo are in `CanvasBar`.

import { useState } from 'react';

interface Props {
  saved: string[];
  onSave: (name: string) => void;
  onLoad: (name: string) => void;
  onRemove: (name: string) => void;
}

/** The name box, Save button and list of saved workspaces.
 *  Example: `<SavedWorkspaces saved={['orders open']} onSave={…} onLoad={…} onRemove={…} />`. */
export function SavedWorkspaces(p: Props) {
  const [name, setName] = useState('');
  return (
    <fieldset className="saved-workspaces" data-testid="saved-workspaces-panel">
      <legend>Saved views</legend>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim()) p.onSave(name.trim());
          setName('');
        }}
      >
        <input data-testid="workspace-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="Name this view" aria-label="Workspace name" />{' '}
        <button type="submit" data-testid="workspace-save">
          Save
        </button>
      </form>
      {p.saved.length > 0 && (
        <ul className="saved" data-testid="saved-workspaces">
          {p.saved.map((n) => (
            <li key={n}>
              <button type="button" className="name" data-workspace={n} onClick={() => p.onLoad(n)}>
                {n}
              </button>{' '}
              <button type="button" className="small" onClick={() => p.onRemove(n)} aria-label={`Delete ${n}`}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
    </fieldset>
  );
}
