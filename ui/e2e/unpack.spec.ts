import { expect, test, type Page } from '@playwright/test';
import { openFolders, startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);
const button = (page: Page, name: string) => page.getByTestId('details').getByRole('button', { name, exact: true });
const map = (page: Page) => page.getByTestId('canvas');

test('a module opens in place among the others, and closes again', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.goto(server.url);
  await openFolders(page);
  await expect(map(page)).not.toHaveAttribute('data-nodes', '0');
  const before = Number(await map(page).getAttribute('data-nodes'));

  await listed(page, 'python:py.shop.cart').click();
  await button(page, 'Open in place').click();
  // Five functions instead of the module.
  await expect(map(page)).toHaveAttribute('data-nodes', String(before + 4));
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart');
  await expect(map(page)).toHaveAttribute('data-marked', 'python:py.shop.cart');
  await expect(page.getByTestId('open-module')).toHaveCount(0);

  // Selecting a function marks the function itself.
  await page.getByRole('button', { name: 'Functions of cart.py' }).click();
  await listed(page, 'python:py.shop.cart/checkout').click();
  await expect(map(page)).toHaveAttribute('data-marked', 'python:py.shop.cart/checkout');

  // A second one, then both survive a reload and a look inside a module.
  await listed(page, 'rust:till::tax').click();
  await button(page, 'Open in place').click();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart rust:till::tax');
  await page.reload();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart rust:till::tax');
  await button(page, 'Open').click();
  await expect(page.getByTestId('open-module')).toContainText('till::tax');
  await expect(map(page)).not.toHaveAttribute('data-opened', /./);
  await page.getByRole('button', { name: 'All modules' }).click();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart rust:till::tax');

  await button(page, 'Close in place').click();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart');
  await openFolders(page);
  await page.getByRole('button', { name: 'Functions of cart.py' }).click();
  await listed(page, 'python:py.shop.cart/checkout').click();
  await button(page, 'Close in place').click();
  await expect(map(page)).toHaveAttribute('data-nodes', String(before));
  await expect(map(page)).toHaveAttribute('data-marked', 'python:py.shop.cart');
  expect(errors).toEqual([]);
});

test('undo and redo cover opening in place', async ({ page }) => {
  await page.goto(server.url);
  await openFolders(page);
  await listed(page, 'python:py.shop.cart').click();
  await button(page, 'Open in place').click();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart');
  await page.goBack();
  await expect(map(page)).not.toHaveAttribute('data-opened', /./);
  await expect(button(page, 'Open in place')).toBeVisible();
  await page.goForward();
  await expect(map(page)).toHaveAttribute('data-opened', 'python:py.shop.cart');
  await expect(button(page, 'Close in place')).toBeVisible();
});
