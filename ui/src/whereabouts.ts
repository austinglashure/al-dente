// Where a caller or callee is, in the words shown next to its name.

import { moduleOf } from './model';
import { TOP_LEVEL } from './topLevel';
import type { Neighbor } from './types';

/** Whether this is a module: next to functions, it stands for its code outside any function. */
export const isTopLevel = (n: Neighbor): boolean => moduleOf(n.id) === n.id;

/** What to say about a function's caller or callee.
 *  Example: `go:main/run` is in `main`; `go:main` itself is `top-level code`. */
export const whereabouts = (n: Neighbor): string => (isTopLevel(n) ? TOP_LEVEL : moduleOf(n.id).slice(n.id.indexOf(':') + 1));
