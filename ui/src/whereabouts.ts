// Where a caller or callee is, in the words shown next to its name.

import { moduleOf } from './model';
import type { Neighbor } from './types';

/** Whether this is a module: next to functions, it stands for its code outside any function. */
export const isTopLevel = (n: Neighbor): boolean => moduleOf(n.id) === n.id;

/** What to say about a function's caller or callee.
 *  Example: `go:main/run` is in `main`; `go:main` itself is `outside any function`. */
export const whereabouts = (n: Neighbor): string => (isTopLevel(n) ? 'outside any function' : moduleOf(n.id).slice(n.id.indexOf(':') + 1));
