// Starts the real `aldente` on a copy of a fixture (outside the repository,
// so the fixture is its own root) and returns its URL. `lena` is the stand-in
// from crates/aldente-lena/examples/fake_lena.rs, which writes a real store.

import type { Page } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export interface Server {
  url: string;
  close: () => void;
}

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const exe = process.platform === 'win32' ? '.exe' : '';
const built = join(repoRoot, 'target', 'debug');
const binary = process.env.ALDENTE_BIN ?? join(built, `aldente${exe}`);

/** Opens every folder in the module list.
 *  Example: `await page.goto(s.url); await openFolders(page);` */
export async function openFolders(page: Page): Promise<void> {
  const list = page.getByTestId('list');
  await list.getByRole('button').first().waitFor();
  const closed = list.locator('.folder[aria-expanded="false"]');
  while ((await closed.count()) > 0) await closed.first().click();
}

/** Copies `fixtures/<name>`, runs `aldente` on it, and resolves once it
 *  prints its URL.
 *  Example: `const s = await startServer('poly-mini'); await page.goto(s.url); s.close();` */
export function startServer(fixture: string): Promise<Server> {
  const dir = mkdtempSync(join(tmpdir(), 'aldente-e2e-'));
  cpSync(join(repoRoot, 'fixtures', fixture), join(dir, 'repo'), { recursive: true });
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  copyFileSync(join(built, 'examples', `fake_lena${exe}`), join(bin, `lena${exe}`));
  const child: ChildProcess = spawn(binary, ['--no-open', '--json', join(dir, 'repo')], {
    env: { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH ?? ''}`, ALDENTE_CACHE_DIR: join(dir, 'cache') },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const close = () => {
    child.kill();
    rmSync(dir, { recursive: true, force: true });
  };
  return new Promise((resolvePromise, reject) => {
    let out = '';
    child.stdout?.on('data', (chunk: Buffer) => {
      out += chunk.toString();
      if (out.includes('\n}\n')) {
        const env = JSON.parse(out.slice(0, out.indexOf('\n}\n') + 2)) as { data: { url: string } };
        resolvePromise({ url: env.data.url, close });
      }
    });
    child.on('exit', (code) => reject(new Error(`aldente exited with ${code}`)));
  });
}
