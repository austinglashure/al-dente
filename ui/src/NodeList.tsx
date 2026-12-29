// The left panel's list: modules as a folder tree, or names one below the
// other. Every repository string is rendered as React text.

import type { Folder } from './tree';
import type { GNode } from './types';

interface Pick {
  selected: string | null;
  onSelect: (id: string) => void;
  onOpen: (n: GNode) => void;
}

/** One module or function.
 *  Example: `<NodeRow node={n} label="api.ts" selected={null} onSelect={…} onOpen={…} />`. */
export function NodeRow({ node, label, selected, onSelect, onOpen }: Pick & { node: GNode; label: string }) {
  return (
    <li className={node.id === selected ? 'selected' : ''}>
      <button type="button" data-node-id={node.id} title={node.id} onClick={() => onSelect(node.id)} onDoubleClick={() => onOpen(node)}>
        {label}
      </button>
    </li>
  );
}

/** What is in a folder: its folders, then its modules.
 *  Example: `<FolderRows folder={tree(modules)} open={new Set(['src'])} onToggle={…} … />`. */
export function FolderRows({ folder, open, onToggle, ...pick }: Pick & { folder: Folder; open: ReadonlySet<string>; onToggle: (path: string) => void }) {
  return (
    <>
      {folder.folders.map((f) => (
        <li key={f.path}>
          <button type="button" className="folder" aria-expanded={open.has(f.path)} title={f.path} onClick={() => onToggle(f.path)}>
            {f.name}
          </button>
          {open.has(f.path) && (
            <ul>
              <FolderRows folder={f} open={open} onToggle={onToggle} {...pick} />
            </ul>
          )}
        </li>
      ))}
      {folder.modules.map((m) => (
        <NodeRow key={m.node.id} node={m.node} label={m.label} {...pick} />
      ))}
    </>
  );
}
