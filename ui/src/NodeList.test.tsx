import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { FolderRows } from './NodeList';
import { tree } from './tree';
import type { GNode } from './types';

afterEach(cleanup);
const nothing = () => undefined;
const mod = (name: string, members?: number): GNode => ({ id: `go:${name}`, kind: 'module', name, lang: 'python', members, loc: { file: `${name}.py`, line: 1 } });
const fn = (name: string, line: number): GNode => ({ id: `go:a/${name}`, kind: 'definition', name, lang: 'python', loc: { file: 'a.py', line } });

function show(modules: GNode[], outlines: Map<string, { nodes: GNode[]; truncated: boolean }>, selected: string | null = null) {
  render(
    <ul>
      <FolderRows folder={tree(modules)} open={new Set(outlines.keys())} outlines={outlines} onToggle={nothing} onToggleModule={nothing} selected={selected} onSelect={nothing} onOpen={nothing} onSelectedShown={nothing} />
    </ul>,
  );
}

test('only a module with functions can be opened', () => {
  show([mod('a', 2), mod('b', 0), mod('c')], new Map());
  expect(screen.getAllByRole('button').map((b) => b.getAttribute('aria-label') ?? b.textContent)).toEqual(['Functions of a.py', 'a.py', 'b.py', 'c.py']);
});

test('functions are listed as in the file, with a note when some are left out', () => {
  show([mod('a', 300)], new Map([['go:a', { nodes: [fn('late', 9), fn('early', 2)], truncated: true }]]));
  expect(screen.getAllByRole('listitem').map((li) => li.textContent).slice(1)).toEqual(['early', 'late', 'The 2 busiest of 300; search finds the rest.']);
});
