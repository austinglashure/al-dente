// What opening a node does to the breadcrumb.

/** A breadcrumb level that may name the node it opened. */
export interface IdentifiedCrumb {
  id?: string;
}

export type OpenStep = { kind: 'new' } | { kind: 'here' } | { kind: 'back'; to: number };

/** Opening a node already in the path never adds a second level for it:
 *  if it is the open level nothing happens, if it is earlier the path goes
 *  back to it.
 *  Example: `openStep([root, a, b], 'a')` is `{kind: 'back', to: 1}`. */
export function openStep(crumbs: IdentifiedCrumb[], id: string): OpenStep {
  const at = crumbs.findIndex((c) => c.id === id);
  if (at === -1) return { kind: 'new' };
  return at === crumbs.length - 1 ? { kind: 'here' } : { kind: 'back', to: at };
}
