// The left panel's list: modules as a folder tree, or names one below the
// other. Every repository string is rendered as React text.

import { useState } from 'react';
import type { Folder } from './tree';
import type { GNode } from './types';

interface Pick {
  selected: string | null;
  onSelect: (id: string) => void;
  onOpen: (n: GNode) => void;
}

/** One module or function. It flashes when it becomes the selected one, however that happened.
 *  Example: `<NodeRow node={n} label="api.ts" selected={null} onSelect={…} onOpen={…} />`. */
export function NodeRow({ node, label, selected, onSelect, onOpen }: Pick & { node: GNode; label: string }) {
  const isSelected = node.id === selected;
  return (
    <li className={isSelected ? 'selected' : ''}>
      <button type="button" className="button" data-node-id={node.id} title={node.id} onClick={() => onSelect(node.id)} onDoubleClick={() => onOpen(node)}>
        {isSelected && <span className="flash" />}
        {label}
      </button>
    </li>
  );
}

type Rows = Pick & { folder: Folder; open: ReadonlySet<string>; onToggle: (path: string) => void };

/** What is in a folder: its folders, then its modules.
 *  Example: `<FolderRows folder={tree(modules)} open={new Set(['src'])} onToggle={…} … />`. */
export function FolderRows({ folder, open, onToggle, ...pick }: Rows) {
  return (
    <>
      {folder.folders.map((f) => (
        <FolderRow key={f.path} folder={f} open={open} onToggle={onToggle} {...pick} />
      ))}
      {folder.modules.map((m) => (
        <NodeRow key={m.node.id} node={m.node} label={m.label} {...pick} />
      ))}
    </>
  );
}

/** One folder and, while it is open, what is in it. It flashes when it opens or closes. */
function FolderRow(props: Rows) {
  const { folder, open, onToggle } = props;
  const isOpen = open.has(folder.path);
  const [seen, setSeen] = useState({ isOpen, changes: 0 });
  if (seen.isOpen !== isOpen) setSeen({ isOpen, changes: seen.changes + 1 });
  return (
    <li>
      <button type="button" className="button folder" aria-expanded={isOpen} title={folder.path} onClick={() => onToggle(folder.path)}>
        {seen.changes > 0 && <span key={seen.changes} className="flash" />}
        {folder.name}
      </button>
      {isOpen && (
        <ul>
          <FolderRows {...props} />
        </ul>
      )}
    </li>
  );
}
