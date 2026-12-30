import { expect, test, type Page } from '@playwright/test';
import { openFolders, startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);

test('modules of every language, then a function with its calls and source', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.goto(server.url);
  await openFolders(page);
  for (const id of ['clojure:shop.core', 'python:py.shop.cart', 'go:main', 'rust:till::tax', 'java:java.shop.Shop', 'typescript:web.till']) {
    await expect(listed(page, id)).toBeVisible();
  }
  await expect(page.getByTestId('canvas').locator('canvas').first()).toBeVisible();

  await listed(page, 'python:py.shop.cart').dblclick();
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await listed(page, 'python:py.shop.cart/checkout').click();
  const details = page.getByTestId('details');
  await expect(details).toContainText('py/shop/cart.py:16');
  // The whole function and nothing else, coloured.
  const code = page.getByTestId('source').locator('code');
  await expect(code).toHaveText('def checkout(cart):\n    cart.add("a")\n    cart.add("b")\n    return close(cart)', { useInnerText: true });
  await expect(page.getByTestId('source').locator('.ln')).toHaveText('16\n17\n18\n19', { useInnerText: true });
  const colour = (e: Element) => getComputedStyle(e).color;
  expect(await code.locator('.hljs-keyword').first().evaluate(colour)).not.toBe(await code.evaluate(colour));
  await details.getByTestId('callees').getByRole('button', { name: 'Cart.add' }).click();
  await expect(details.locator('h2')).toHaveText('Cart.add');
  await expect(details.getByTestId('callers')).toContainText('checkout');

  await page.getByRole('button', { name: 'All modules' }).click();
  await expect(listed(page, 'go:main')).toBeVisible();
  expect(errors).toEqual([]);
});

test('a module shows its whole file', async ({ page }) => {
  await page.goto(server.url);
  await openFolders(page);
  await listed(page, 'python:py.shop.cart').click();
  const source = page.getByTestId('source');
  await expect(source).toContainText('def validate(item):');
  await expect(source).toContainText('checkout(Cart())');
  await expect(source.locator('.ln')).toContainText(/^1\n2\n/);
});

test('search finds a function anywhere; its module opens on request', async ({ page }) => {
  await page.goto(server.url);
  await page.getByRole('searchbox').fill('rate');
  await listed(page, 'rust:till::tax/rate').click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('rate');
  await expect(page.getByTestId('open-module')).toHaveCount(0);
  await page.getByRole('button', { name: 'Show on the map' }).click();
  await expect(page.getByTestId('open-module')).toContainText('till::tax');
  await expect(page.getByRole('button', { name: 'Show on the map' })).toHaveCount(0);
});

test('it fits a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto(server.url);
  await openFolders(page);
  await expect(listed(page, 'go:main')).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
