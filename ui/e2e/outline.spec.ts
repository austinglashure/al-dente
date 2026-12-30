import { expect, test, type Page } from '@playwright/test';
import { openFolders, startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);
const arrow = (page: Page, file: string) => page.getByTestId('list').getByRole('button', { name: `Functions of ${file}` });

test("a module's functions open under it, in the file's order, and the map stays", async ({ page }) => {
  await page.goto(server.url);
  await openFolders(page);
  await arrow(page, 'cart.py').click();
  await expect(arrow(page, 'cart.py')).toHaveAttribute('aria-expanded', 'true');
  const under = page.locator('[data-testid="list"] [data-node-id^="python:py.shop.cart/"]');
  await expect(under).toHaveText(['Cart', 'Cart.add', 'Cart.save', 'validate', 'checkout']);
  await expect(page.getByTestId('open-module')).toHaveCount(0);
  await expect(page.getByTestId('details')).toHaveCount(0);
  await arrow(page, 'cart.py').click();
  await expect(under).toHaveCount(0);
});

test('the tree stays when a function or module is opened', async ({ page }) => {
  await page.goto(server.url);
  await openFolders(page);
  await arrow(page, 'cart.py').click();
  await listed(page, 'python:py.shop.cart/checkout').dblclick();
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await expect(listed(page, 'python:py.shop.cart/checkout')).toBeVisible();
  await expect(listed(page, 'go:main')).toBeVisible();
  // Reloaded inside a module: the tree is back, open at the function.
  await page.reload();
  await expect(listed(page, 'python:py.shop.cart/checkout')).toBeVisible();
  await expect(page.getByTestId('list').getByRole('button', { name: 'web', exact: true })).toBeVisible();
});

test('a function selected elsewhere is opened and scrolled to in the tree', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 220 });
  await page.goto(server.url);
  await openFolders(page);
  await page.getByRole('searchbox').fill('total');
  await listed(page, 'php:php.total/total').click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('total');
  // Typed, because the browser scrolls to a field that is typed in.
  await page.getByRole('searchbox').press('Control+a');
  await page.getByRole('searchbox').press('Backspace');
  await page.waitForTimeout(300);
  await expect(listed(page, 'php:php.total/total')).toBeInViewport();
  await page.getByRole('searchbox').pressSequentially('till');
  await listed(page, 'typescript:web.till').click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('web/till.ts');
  await page.getByRole('searchbox').press('Control+a');
  await page.getByRole('searchbox').press('Backspace');
  await page.waitForTimeout(300);
  await expect(listed(page, 'typescript:web.till')).toBeInViewport();
  await expect(page.getByRole('searchbox')).toBeInViewport();
});

test('selecting never changes the map, only what is marked on it', async ({ page }) => {
  await page.goto(server.url);
  await openFolders(page);
  const map = page.getByTestId('canvas');
  const modules = await map.getAttribute('data-nodes');
  await arrow(page, 'cart.py').click();
  await listed(page, 'python:py.shop.cart/checkout').click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('checkout');
  await expect(map).toHaveAttribute('data-marked', 'python:py.shop.cart');
  await expect(map).toHaveAttribute('data-nodes', modules ?? '');
  await expect(page.getByTestId('open-module')).toHaveCount(0);

  await listed(page, 'python:py.shop.cart/checkout').dblclick();
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await expect(map).toHaveAttribute('data-marked', 'python:py.shop.cart/checkout');
  // Neither a module nor a function of another one leaves the open module.
  await listed(page, 'go:main').click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('main');
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await expect(map).not.toHaveAttribute('data-marked', /./);
});
