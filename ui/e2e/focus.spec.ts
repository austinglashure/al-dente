import { expect, test, type Page } from '@playwright/test';
import { openFolders, startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);
const map = (page: Page) => page.getByTestId('canvas');
const cart = 'python:py.shop.cart';

/** `cart.py` on its own, with `checkout` selected. */
async function start(page: Page) {
  await page.goto(server.url);
  await openFolders(page);
  await listed(page, cart).dblclick();
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await listed(page, `${cart}/checkout`).click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('checkout');
}

test('a click only marks what is clicked; focus adds its callers and callees', async ({ page }) => {
  await start(page);
  await expect(map(page)).toHaveAttribute('data-marked', `${cart}/checkout`);
  await expect(map(page)).not.toHaveAttribute('data-callees', /./);
  await expect(map(page)).toHaveAttribute('data-faded', '0');
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(map(page)).toHaveAttribute('data-callees', new RegExp(`${cart}/Cart.add`));
});

test('focus fades the rest, stays while looking around, and can be undone', async ({ page }) => {
  await start(page);
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(map(page)).not.toHaveAttribute('data-faded', '0');
  const faded = await map(page).getAttribute('data-faded');
  await page.getByTestId('callees').getByRole('button', { name: 'Cart.add' }).click();
  await expect(page.getByTestId('details').locator('h2')).toHaveText('Cart.add');
  const stop = page.getByRole('button', { name: 'Stop focusing on checkout' });
  await expect(stop).toBeVisible();
  await page.reload();
  await expect(stop).toBeVisible();
  await stop.click();
  await expect(map(page)).toHaveAttribute('data-faded', '0');
  await expect(stop).toHaveCount(0);
  await page.goBack();
  await expect(stop).toBeVisible();
  await page.goBack();
  await expect(map(page)).toHaveAttribute('data-faded', faded ?? '');
});

test('a click on an empty part of the map clears the selection', async ({ page }) => {
  await start(page);
  const box = await map(page).boundingBox();
  if (!box) throw new Error('no map');
  await page.mouse.click(box.x + 8, box.y + 8);
  await expect(page.getByTestId('details')).toHaveCount(0);
  await expect(map(page)).not.toHaveAttribute('data-marked', /./);
});
