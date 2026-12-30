import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { Details, type Selected } from './Details';

afterEach(cleanup);
const near = (id: string) => ({ id, name: id.slice(id.indexOf('/') + 1) });
const show = (node: Selected['node'], callers: Selected['callers']) => {
  render(<Details d={{ node, callers, callees: [], top_level_callees: [], source: null }} openModule={null} inPlace={false} onMap={false} focused={false} impact={null} onFocus={() => undefined} onImpact={() => undefined} onSelect={() => undefined} onOpen={() => undefined} onPlace={() => undefined} />);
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

test("a file that calls a function when it loads says so", () => {
  const f = { id: 'go:api/f', kind: 'definition' as const, name: 'f', lang: 'go', module: 'api' };
  const callers = [{ id: 'go:api', name: 'api' }, { id: 'go:api/g', name: 'g' }, { id: 'go:main', name: 'main' }];
  expect(show(f, callers)).toEqual([
    ['api', 'outside any function'],
    ['g', undefined],
    ['main', 'outside any function'],
  ]);
});

test("a module's callers are modules, so there is nothing to tell apart", () => {
  const rows = show({ id: 'go:main', kind: 'module', name: 'main', lang: 'go' }, [{ id: 'go:cart', name: 'cart' }]);
  expect(rows).toEqual([['cart', undefined]]);
});

test('a file lists the functions it calls outside any function, its own first', () => {
  const main = { id: 'typescript:main', kind: 'module' as const, name: 'main', lang: 'typescript' };
  const panel = (top_level_callees: Selected['callees']) =>
    render(<Details d={{ node: main, callers: [], callees: [{ id: 'typescript:api', name: 'api' }], top_level_callees, source: null }} openModule={null} inPlace={false} onMap={false} focused={false} impact={null} onFocus={() => undefined} onImpact={() => undefined} onSelect={() => undefined} onOpen={() => undefined} onPlace={() => undefined} />);
  panel([near('typescript:api/load'), near('typescript:main/refresh')]);
  const list = screen.getByTestId('called-outside-any-function');
  expect(list.querySelector('h3')?.textContent).toBe('Called outside any function (2)');
  expect([...list.querySelectorAll('li')].map((li) => [li.querySelector('button')?.textContent, li.querySelector('.elsewhere')?.textContent])).toEqual([
    ['refresh', undefined],
    ['load', 'api'],
  ]);
  cleanup();
  // Most files make no such calls, and functions never do.
  panel([]);
  expect(screen.queryByTestId('called-outside-any-function')).toBeNull();
});

const text = (node: Selected['node']) => {
  render(<Details d={{ node, callers: [], callees: [], top_level_callees: [], source: null }} openModule={null} inPlace={false} onMap={false} focused={false} impact={null} onFocus={() => undefined} onImpact={() => undefined} onSelect={() => undefined} onOpen={() => undefined} onPlace={() => undefined} />);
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

const buttons = (node: Selected['node'], where: { openModule?: string; inPlace?: boolean; onMap?: boolean; focused?: boolean }, callees: Selected['callees'] = []) => {
  const at = { openModule: null, inPlace: false, onMap: false, focused: false, impact: null, onFocus: () => undefined, onImpact: () => undefined, ...where };
  render(<Details d={{ node, callers: [], callees, top_level_callees: [], source: null }} {...at} onSelect={() => undefined} onOpen={() => undefined} onPlace={() => undefined} />);
  const names = screen.queryAllByRole('button').map((b) => b.textContent);
  cleanup();
  return names;
};

test('a module with functions can be opened, on its own or in place', () => {
  const module = { id: 'go:main', kind: 'module' as const, name: 'main', lang: 'go', members: 2 };
  expect(buttons(module, { onMap: true })).toEqual(['Open', 'Open in place', 'Impact']);
  expect(buttons(module, { inPlace: true })).toEqual(['Open', 'Close in place', 'Impact']);
  expect(buttons(module, { openModule: 'go:main' })).toEqual(['Open in place', 'Impact']);
  expect(buttons({ ...module, members: 0 }, { onMap: true })).toEqual([]);
});

test('a function can be shown on the map, and close the module it is in', () => {
  const run = { id: 'go:main/run', kind: 'definition' as const, name: 'run', lang: 'go', module: 'main' };
  expect(buttons(run, {})).toEqual(['Show on the map', 'Impact']);
  expect(buttons(run, { inPlace: true, onMap: true })).toEqual(['Close in place', 'Impact']);
  // One that is not among the functions shown in place.
  expect(buttons(run, { inPlace: true })).toEqual(['Show on the map', 'Close in place', 'Impact']);
  expect(buttons(run, { openModule: 'go:main', onMap: true })).toEqual(['Impact']);
});

test('what has calls can be focused on', () => {
  const run = { id: 'go:main/run', kind: 'definition' as const, name: 'run', lang: 'go', module: 'main' };
  const calls = [near('go:cart/add')];
  expect(buttons(run, { onMap: true }, calls)).toEqual(['Focus', 'Impact', 'add']);
  expect(buttons(run, { onMap: true, focused: true }, calls)).toEqual(['Stop focusing', 'Impact', 'add']);
});
