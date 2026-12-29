import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import { repoFile, startServer, type Server } from './server';

// Leña's adapters are stood in for by scripts that print what the real ones
// printed for this fixture (fixtures/poly-mini/record.sh). Unix only.
test.skip(process.platform === 'win32', 'the stand-in adapters are shell scripts');

const listed = (page: Page, id: string) => page.locator(`[data-testid="node-list"] [data-node-id="${id}"]`);

/** A home directory whose `.lena/bin` holds the stand-in adapters. */
function fakeHome(): string {
  const home = mkdtempSync(join(tmpdir(), 'aldente-home-'));
  const bin = join(home, '.lena', 'bin');
  mkdirSync(bin, { recursive: true });
  const recorded = repoFile('fixtures/poly-mini/recorded');
  const scripts = {
    'lena-adapter-treesitter': `/bin/cat "${recorded}/$4.edn"`, // --manifest M --lang L
    'lena-adapter-go': `/bin/cat "${recorded}/go.edn"`,
    'lena-adapter-rust': `/bin/cat "${recorded}/rust.edn"`,
  };
  for (const [name, line] of Object.entries(scripts)) {
    writeFileSync(join(bin, name), `#!/bin/sh\n${line}\n`);
    chmodSync(join(bin, name), 0o755);
  }
  return home;
}

test.describe('poly-mini: many languages in one repository', () => {
  let server: Server;
  let home: string;
  test.beforeAll(async () => {
    home = fakeHome();
    server = await startServer('poly-mini', { HOME: home });
  });
  test.afterAll(() => {
    server.close();
    rmSync(home, { recursive: true, force: true });
  });

  test('each language is on the canvas, and a function opens with its calls and source', async ({ page }) => {
    await page.goto(server.url);
    for (const id of ['clj:.//shop.core', 'python:.//py.shop.cart', 'go:.//main', 'rust:.//till::tax', 'javasrc:.//java.shop.Shop', 'typescript:.//web.till']) {
      await expect(listed(page, id)).toBeVisible();
    }
    await page.locator('[data-open="python:.//py.shop.cart"]').click();
    await listed(page, 'python:.//py.shop.cart/checkout').click();
    const details = page.getByTestId('details');
    await expect(details).toContainText('python, read by Leña');
    await expect(details).toContainText('py/shop/cart.py:16:5');
    await expect(details).toContainText('possible · name-match');
    await expect(page.getByTestId('source')).toContainText('def checkout(cart):');
    await details.locator('[data-testid="callee"][data-node-id="python:.//py.shop.cart/Cart.add"]').click();
    await expect(details.locator('h2')).toHaveText('Cart.add');
  });

  test('a crater follows calls in another language', async ({ page }) => {
    await page.goto(server.url);
    await page.getByTestId('search').fill('base');
    await page.getByTestId('search').press('Enter');
    await page.locator('[data-testid="results"] [data-node-id="rust:.//till::tax/base"]').click();
    await page.getByTestId('details').locator('[data-action="crater"]').click();
    await expect(listed(page, 'rust:.//till::tax/rate')).toBeVisible();
  });
});
