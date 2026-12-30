import { expect, test, type Page } from '@playwright/test';
import { startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const map = (page: Page) => page.getByTestId('canvas');
const heading = (page: Page) => page.getByTestId('details').locator('h2');
const cart = 'python:py.shop.cart';

test('impact lists everything that could be affected, and why', async ({ page }) => {
  await page.goto(server.url);
  await page.getByRole('searchbox').fill('validate');
  await page.locator(`[data-testid="list"] [data-node-id="${cart}/validate"]`).click();
  await expect(heading(page)).toHaveText('validate');
  await page.getByRole('button', { name: 'Show on the map' }).click();
  await page.getByRole('button', { name: 'Impact', exact: true }).click();

  // `checkout` calls `Cart.add`, which calls `validate`.
  const impact = page.getByTestId('impact');
  await expect(impact).toContainText('2 functions in 1 module could be affected');
  await expect(map(page)).toHaveAttribute('data-lit', new RegExp(`${cart}/checkout`));
  await expect(map(page)).not.toHaveAttribute('data-faded', '0');

  await impact.getByRole('button', { name: 'checkout' }).click();
  await expect(heading(page)).toHaveText('checkout');
  await expect(impact).toContainText('2 steps away');
  await expect(impact.locator('li button')).toHaveText(['checkout', 'Cart.add', 'validate']);

  // It stays through a reload, and can be stopped and undone.
  await page.reload();
  const stop = page.getByRole('button', { name: 'Stop showing the impact of validate' });
  await expect(stop).toBeVisible();
  await stop.click();
  await expect(impact).toHaveCount(0);
  await expect(map(page)).toHaveAttribute('data-faded', '0');
  await page.goBack();
  await expect(impact).toContainText('2 steps away');

  // Focus takes its place.
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(impact).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Stop focusing on checkout' })).toBeVisible();
});

test('no callers does not read as safe', async ({ page }) => {
  await page.goto(server.url);
  await page.getByRole('searchbox').fill('checkout');
  await page.locator(`[data-testid="list"] [data-node-id="${cart}/checkout"]`).click();
  await page.getByRole('button', { name: 'Impact', exact: true }).click();
  await expect(page.getByTestId('impact')).toContainText('No callers recorded');
});
