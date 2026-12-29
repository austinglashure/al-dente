import { expect, test, type Page } from '@playwright/test';
import { startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);
const folder = (page: Page, name: string) => page.getByTestId('list').getByRole('button', { name, exact: true });

test('modules are in a folder tree that opens and closes', async ({ page }) => {
  await page.goto(server.url);
  await expect(folder(page, 'web')).toHaveAttribute('aria-expanded', 'false');
  await expect(listed(page, 'typescript:web.till')).toHaveCount(0);
  await folder(page, 'web').click();
  await expect(listed(page, 'typescript:web.till')).toHaveText('till.ts');
  await folder(page, 'web').click();
  await expect(listed(page, 'typescript:web.till')).toHaveCount(0);
  // `py` holds only `shop`, so the two are one row.
  await folder(page, 'py/shop').click();
  await expect(listed(page, 'python:py.shop.cart')).toHaveText('cart.py');
});

test('what is selected elsewhere is shown in the tree', async ({ page }) => {
  await page.goto(server.url);
  await page.getByRole('searchbox').fill('rate');
  await listed(page, 'rust:till::tax/rate').click();
  await expect(page.getByTestId('open-module')).toBeVisible();
  await page.getByRole('searchbox').fill('');
  await page.getByRole('button', { name: 'All modules' }).click();
  await expect(listed(page, 'rust:till::tax')).toBeVisible();
  await expect(listed(page, 'typescript:web.till')).toHaveCount(0);

  await folder(page, 'web').click();
  await listed(page, 'typescript:web.till').dblclick();
  await expect(page.getByTestId('open-module')).toBeVisible();
  await page.goBack();
  await expect(listed(page, 'typescript:web.till')).toBeVisible();
});

test('rows in the list react like buttons', async ({ page }) => {
  await page.goto(server.url);
  const outline = (e: Element) => getComputedStyle(e).borderTopColor;
  const none = 'rgba(0, 0, 0, 0)';
  const web = folder(page, 'web');
  const till = listed(page, 'typescript:web.till');
  await expect(web).toBeVisible();
  await expect(page.locator('.flash')).toHaveCount(0);
  expect(await web.evaluate(outline)).toBe(none);
  await web.hover();
  expect(await web.evaluate(outline)).not.toBe(none);

  const flashing = (row: typeof web) => row.locator('.flash').evaluateAll((all) => all.some((e) => e.getAnimations().length > 0));
  await web.click();
  await expect.poll(() => flashing(web)).toBe(true);
  await expect.poll(() => flashing(web)).toBe(false);
  await web.click();
  await expect.poll(() => flashing(web)).toBe(true);
  await web.click();

  await till.hover();
  expect(await till.evaluate(outline)).not.toBe(none);
  await till.click();
  await expect.poll(() => flashing(till)).toBe(true);
  // Selected by the browser's buttons, not by a click.
  await listed(page, 'typescript:web.price').click();
  await expect.poll(() => flashing(till)).toBe(false);
  await page.goBack();
  await expect.poll(() => flashing(till)).toBe(true);
});

test('callers and callees react like buttons', async ({ page }) => {
  await page.goto(server.url);
  await page.getByRole('searchbox').fill('checkout');
  await listed(page, 'python:py.shop.cart/checkout').click();
  const callee = page.getByTestId('callees').getByRole('button', { name: 'Cart.add' });
  const outline = (e: Element) => getComputedStyle(e).borderTopColor;
  await expect(callee).toBeVisible();
  expect(await callee.evaluate(outline)).toBe('rgba(0, 0, 0, 0)');
  await callee.hover();
  expect(await callee.evaluate(outline)).not.toBe('rgba(0, 0, 0, 0)');
});
