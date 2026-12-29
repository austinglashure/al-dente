import { expect, test } from 'vitest';
import { foldersOf, tree } from './tree';
import type { GNode } from './types';

const mod = (id: string, file: string): GNode => ({ id, kind: 'module', name: id.slice(id.indexOf(':') + 1), lang: id.slice(0, id.indexOf(':')), loc: { file, line: 1 } });

test('modules sit in the folders their files are in, folders first', () => {
  const t = tree([mod('typescript:vite.config', 'vite.config.ts'), mod('typescript:src.panel', 'src/panel.ts'), mod('typescript:src.api', 'src/api.ts'), mod('typescript:src.ski.score', 'src/ski/score.ts')]);
  expect(t.modules.map((m) => m.label)).toEqual(['vite.config.ts']);
  const src = t.folders[0];
  expect([src?.name, src?.path]).toEqual(['src', 'src']);
  expect(src?.modules.map((m) => m.label)).toEqual(['api.ts', 'panel.ts']);
  expect(src?.folders.map((f) => f.path)).toEqual(['src/ski']);
});

test('a folder with nothing but one folder in it is one row', () => {
  const t = tree([mod('java:org.shop.A', 'src/main/java/A.java'), mod('java:org.shop.B', 'src/main/java/B.java')]);
  expect(t.folders.map((f) => [f.name, f.path, f.modules.length])).toEqual([['src/main/java', 'src/main/java', 2]]);
});

test('a module that is not one file is shown by its own name', () => {
  const t = tree([mod('go:server', 'server/a.go'), mod('clojure:x.one', 'x.clj'), mod('clojure:x.two', 'x.clj')]);
  expect(t.folders[0]?.modules.map((m) => m.label)).toEqual(['server']);
  expect(t.modules.map((m) => m.label)).toEqual(['x.clj (x.one)', 'x.clj (x.two)']);
});

test('the folders above a file', () => {
  expect(foldersOf('src/ski/score.ts')).toEqual(['src', 'src/ski']);
  expect(foldersOf('main.go')).toEqual([]);
});
