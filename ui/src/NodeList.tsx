// The left panel's list: modules as a folder tree with their functions, or
// search results one below the other. Every repository string is rendered as
// React text.

import { useEffect, useRef, useState } from 'react';
import type { Folder, Leaf } from './tree';
import type { GNode, Payload } from './types';

export type Outline = Pick<Payload, 'nodes' | 'truncated'>;

interface Actions {
  selected: string | null;
  onSelect: (id: string) => void;
  onOpen: (n: GNode) => void;
  /** Called with the row of the selected node when there is one. */
  onSelectedShown: (id: string, row: Element) => void;
}

interface Tree extends Actions {
  /** The open folders' paths and the open modules' IDs. */
  open: ReadonlySet<string>;
  /** The functions of modules opened so far, by module ID. */
  outlines: ReadonlyMap<string, Outline>;
  onToggle: (path: string) => void;
  onToggleModule: (id: string) => void;
}

/** A module's or function's name. It flashes when it becomes the selected one, however that happened. */
function NodeButton({ node, label, selected, onSelect, onOpen, onSelectedShown }: Actions & { node: GNode; label: string }) {
  const button = useRef<HTMLButtonElement>(null);
  const isSelected = node.id === selected;
  useEffect(() => {
    if (isSelected && button.current) onSelectedShown(node.id, button.current);
  }, [isSelected, node.id, onSelectedShown]);
  return (
    <button ref={button} type="button" className={isSelected ? 'button selected' : 'button'} data-node-id={node.id} title={node.id} onClick={() => onSelect(node.id)} onDoubleClick={() => onOpen(node)}>
      {isSelected && <span className="flash" />}
      {label}
    </button>
  );
}

/** One search result or function.
 *  Example: `<NodeRow node={n} label="checkout" selected={null} onSelect={…} … />`. */
export function NodeRow(props: Actions & { node: GNode; label: string }) {
  return (
    <li>
      <NodeButton {...props} />
    </li>
  );
}

/** What is in a folder: its folders, then its modules.
 *  Example: `<FolderRows folder={tree(modules)} open={new Set(['src'])} onToggle={…} … />`. */
export function FolderRows({ folder, ...rest }: Tree & { folder: Folder }) {
  return (
    <>
      {folder.folders.map((f) => (
        <FolderRow key={f.path} folder={f} {...rest} />
      ))}
      {folder.modules.map((m) => (
        <ModuleRow key={m.node.id} leaf={m} {...rest} />
      ))}
    </>
  );
}

/** A new number each time `isOpen` changes, 0 before the first change: the key of a flash. */
function useChanges(isOpen: boolean): number {
  const [seen, setSeen] = useState({ isOpen, changes: 0 });
  if (seen.isOpen !== isOpen) setSeen({ isOpen, changes: seen.changes + 1 });
  return seen.changes;
}

/** One folder and, while it is open, what is in it. It flashes when it opens or closes. */
function FolderRow(props: Tree & { folder: Folder }) {
  const { folder, open, onToggle } = props;
  const isOpen = open.has(folder.path);
  const changes = useChanges(isOpen);
  return (
    <li>
      <button type="button" className="button opens folder" aria-expanded={isOpen} title={folder.path} onClick={() => onToggle(folder.path)}>
        {changes > 0 && <span key={changes} className="flash" />}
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

/** One module with, if it has functions, an arrow that lists them in the file's order. */
function ModuleRow({ leaf, open, outlines, onToggleModule, ...actions }: Tree & { leaf: Leaf }) {
  const { node, label } = leaf;
  const isOpen = open.has(node.id);
  const changes = useChanges(isOpen);
  const outline = isOpen ? outlines.get(node.id) : undefined;
  const functions = [...(outline?.nodes ?? [])].sort((a, b) => (a.loc?.line ?? 0) - (b.loc?.line ?? 0));
  return (
    <li className={node.members ? '' : 'no-arrow'}>
      {!!node.members && (
        <button type="button" className="button opens arrow" aria-expanded={isOpen} aria-label={`Functions of ${label}`} onClick={() => onToggleModule(node.id)}>
          {changes > 0 && <span key={changes} className="flash" />}
        </button>
      )}
      <NodeButton node={node} label={label} {...actions} />
      {outline && (
        <ul className="outline">
          {functions.map((f) => (
            <NodeRow key={f.id} node={f} label={f.name} {...actions} />
          ))}
          {outline.truncated && (
            <li className="muted">
              The {functions.length} busiest of {node.members}; search finds the rest.
            </li>
          )}
        </ul>
      )}
    </li>
  );
}
