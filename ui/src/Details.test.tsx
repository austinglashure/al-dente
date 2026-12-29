import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { Details, type Selected } from './Details';

afterEach(cleanup);
const near = (id: string) => ({ id, name: id.slice(id.indexOf('/') + 1) });
const show = (node: Selected['node'], callers: Selected['callers']) => {
  render(<Details d={{ node, callers, callees: [], source: null }} openModule={null} onSelect={() => undefined} onOpen={() => undefined} />);
  return [...screen.getByTestId('callers').querySelectorAll('li')].map((li) => [li.querySelector('button')?.textContent, li.querySelector('.elsewhere')?.textContent]);
};

test("a function's callers in its own module come first, the others say which module they are in", () => {
  const rows = show({ id: 'go:main/run', kind: 'definition', name: 'run', lang: 'go', module: 'main' }, [near('go:cart/add'), near('go:main/start'), near('go:zoo/feed'), near('go:main/stop')]);
  expect(rows).toEqual([
    ['start', undefined],
    ['stop', undefined],
    ['add', 'cart'],
    ['feed', 'zoo'],
  ]);
});

test("a module's callers are modules, so there is nothing to tell apart", () => {
  const rows = show({ id: 'go:main', kind: 'module', name: 'main', lang: 'go' }, [{ id: 'go:cart', name: 'cart' }]);
  expect(rows).toEqual([['cart', undefined]]);
});

const text = (node: Selected['node']) => {
  render(<Details d={{ node, callers: [], callees: [], source: null }} openModule={null} onSelect={() => undefined} onOpen={() => undefined} />);
  const said = [...screen.getByTestId('details').querySelectorAll('h2, p')].map((e) => e.textContent);
  cleanup();
  return said;
};

test('a module is headed by its file, which says its name and language too', () => {
  expect(text({ id: 'typescript:src.api', kind: 'module', name: 'src.api', lang: 'typescript', loc: { file: 'src/api.ts', line: 1 } })).toEqual(['src/api.ts']);
  // A Go package is not one file.
  expect(text({ id: 'go:server', kind: 'module', name: 'server', lang: 'go', loc: { file: 'server/a.go', line: 1 } })).toEqual(['server', 'server/a.go']);
});

test('a function has its name and where it is', () => {
  expect(text({ id: 'typescript:src.api/get', kind: 'definition', name: 'get', lang: 'typescript', module: 'src.api', loc: { file: 'src/api.ts', line: 7 } })).toEqual(['get', 'src/api.ts:7']);
});
