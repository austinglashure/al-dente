// The module list as folders. Pure functions, tested without a browser.

import type { GNode } from './types';

export interface Leaf {
  /** What to call it inside its folder: usually its file's name. */
  label: string;
  node: GNode;
}

export interface Folder {
  /** Its name in the folder above; more than one level if there is nothing else on the way. */
  name: string;
  /** Its path in the repository, without a slash at the end. */
  path: string;
  folders: Folder[];
  modules: Leaf[];
}

/** The folders a file is in, outermost first.
 *  Example: `foldersOf('src/ski/score.ts')` is `['src', 'src/ski']`. */
export function foldersOf(file: string): string[] {
  const parts = file.split('/').slice(0, -1);
  return parts.map((_, i) => parts.slice(0, i + 1).join('/'));
}

const last = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** Puts modules into the folders their files are in. The result is the repository's root.
 *  Example: a module in `src/api.ts` is `api.ts` in the folder `src`. */
export function tree(modules: GNode[]): Folder {
  const root: Folder = { name: '', path: '', folders: [], modules: [] };
  const folders = new Map([['', root]]);
  const inFile = new Map<string, number>();
  for (const { loc } of modules) if (loc) inFile.set(loc.file, (inFile.get(loc.file) ?? 0) + 1);

  for (const node of modules) {
    const file = node.loc?.file ?? node.name;
    let folder = root;
    for (const path of foldersOf(file)) {
      let next = folders.get(path);
      if (!next) {
        next = { name: last(path), path, folders: [], modules: [] };
        folders.set(path, next);
        folder.folders.push(next);
      }
      folder = next;
    }
    folder.modules.push({ label: label(node, file, (inFile.get(file) ?? 0) > 1), node });
  }
  return tidy(root);
}

/** A Go package is a folder of files, and a Clojure file can hold more than one namespace. */
function label(node: GNode, file: string, shared: boolean): string {
  if (node.lang === 'go') return node.name;
  return shared ? `${last(file)} (${node.name})` : last(file);
}

/** Sorts everything by name, and makes a folder that only holds a folder one row with it. */
function tidy(folder: Folder): Folder {
  const folders = folder.folders.map((f) => {
    const inner = tidy(f);
    const only = inner.modules.length === 0 && inner.folders.length === 1 ? inner.folders[0] : undefined;
    return only ? { ...only, name: `${inner.name}/${only.name}` } : inner;
  });
  return {
    ...folder,
    folders: folders.sort((a, b) => a.name.localeCompare(b.name)),
    modules: [...folder.modules].sort((a, b) => a.label.localeCompare(b.label)),
  };
}
