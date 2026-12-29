import { expect, test, type Page } from '@playwright/test';
import { openFolders, startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const listed = (page: Page, id: string) => page.locator(`[data-testid="list"] [data-node-id="${id}"]`);
const heading = (page: Page) => page.getByTestId('details').locator('h2');
const undo = (page: Page) => page.getByRole('button', { name: 'Undo' });
const redo = (page: Page) => page.getByRole('button', { name: 'Redo' });

/** Map → module selected → its functions → `checkout` → `Cart.add`. */
async function walk(page: Page) {
  await page.goto(server.url);
  await openFolders(page);
  await listed(page, 'python:py.shop.cart').click();
  await expect(heading(page)).toHaveText('py/shop/cart.py');
  await page.getByRole('button', { name: 'Show its functions' }).click();
  await listed(page, 'python:py.shop.cart/checkout').click();
  await expect(heading(page)).toHaveText('checkout');
  await page.getByTestId('callees').getByRole('button', { name: 'Cart.add' }).click();
  await expect(heading(page)).toHaveText('Cart.add');
}

test("the browser's back and forward undo and redo", async ({ page }) => {
  await walk(page);
  await page.goBack();
  await expect(heading(page)).toHaveText('checkout');
  await page.goBack();
  await expect(heading(page)).toHaveText('py/shop/cart.py');
  await expect(page.getByTestId('open-module')).toBeVisible();
  await page.goBack();
  await expect(page.getByTestId('open-module')).toHaveCount(0);
  await expect(listed(page, 'go:main')).toBeVisible();
  await page.goBack();
  await expect(page.getByTestId('details')).toHaveCount(0);
  for (let i = 0; i < 4; i++) await page.goForward();
  await expect(heading(page)).toHaveText('Cart.add');
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
});

test('the buttons and Ctrl+Z do the same, and a new step drops what was undone', async ({ page }) => {
  await page.goto(server.url);
  await expect(undo(page)).toBeDisabled();
  await expect(redo(page)).toBeDisabled();
  await walk(page);
  await undo(page).click();
  await expect(heading(page)).toHaveText('checkout');
  await redo(page).click();
  await expect(heading(page)).toHaveText('Cart.add');
  await expect(redo(page)).toBeDisabled();
  await page.keyboard.press('Control+z');
  await expect(heading(page)).toHaveText('checkout');
  await page.keyboard.press('Control+Shift+z');
  await expect(heading(page)).toHaveText('Cart.add');
  await page.keyboard.press('Control+z');
  await expect(heading(page)).toHaveText('checkout');
  await page.keyboard.press('Control+y');
  await expect(heading(page)).toHaveText('Cart.add');

  await undo(page).click();
  await expect(heading(page)).toHaveText('checkout');
  await page.getByRole('button', { name: 'All modules' }).click();
  await expect(redo(page)).toBeDisabled();
  await undo(page).click();
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
});

test('undo stops at the first view, and typing keeps its own undo', async ({ page }) => {
  await walk(page);
  for (let i = 0; i < 12; i++) await page.keyboard.press('Control+z');
  await expect(undo(page)).toBeDisabled();
  await expect(listed(page, 'go:main')).toBeVisible();

  await listed(page, 'go:main').click();
  await expect(heading(page)).toHaveText('main');
  await page.getByRole('searchbox').fill('rate');
  await page.keyboard.press('Control+z');
  await expect(page.getByRole('searchbox')).toHaveValue('');
  await expect(heading(page)).toHaveText('main');
});

test('a reload keeps the view and its undo', async ({ page }) => {
  await walk(page);
  await undo(page).click();
  await expect(heading(page)).toHaveText('checkout');
  await page.reload();
  await expect(heading(page)).toHaveText('checkout');
  await expect(page.getByTestId('open-module')).toContainText('py.shop.cart');
  await redo(page).click();
  await expect(heading(page)).toHaveText('Cart.add');
});

test('the button reacts however the step was made, every time', async ({ page }) => {
  await walk(page);
  const flash = (button: 'Undo' | 'Redo') => page.getByRole('button', { name: button }).locator('.flash');
  await expect(page.locator('nav .flash')).toHaveCount(0);
  const running = (button: 'Undo' | 'Redo') => flash(button).evaluate((e) => e.getAnimations().length > 0);

  await page.goBack();
  await expect(heading(page)).toHaveText('checkout');
  expect(await running('Undo')).toBe(true);
  await expect(flash('Redo')).toHaveCount(0);
  await expect.poll(() => running('Undo')).toBe(false);

  await page.keyboard.press('Control+z');
  await expect.poll(() => running('Undo')).toBe(true);
  await page.goForward();
  await expect.poll(() => running('Redo')).toBe(true);
  await expect(flash('Undo')).toHaveCount(0);
  await expect.poll(() => running('Redo')).toBe(false);
  await redo(page).click();
  await expect.poll(() => running('Redo')).toBe(true);
});

test('a button has no outline until the mouse is over it or it reacts', async ({ page }) => {
  await walk(page);
  const outline = (e: Element) => getComputedStyle(e).borderTopColor;
  const none = 'rgba(0, 0, 0, 0)';
  await page.mouse.move(640, 500);
  for (const name of ['Undo', 'Redo', 'All modules']) {
    expect(await page.getByRole('button', { name }).evaluate(outline), name).toBe(none);
  }
  for (const name of ['Undo', 'All modules']) {
    await page.getByRole('button', { name }).hover();
    expect(await page.getByRole('button', { name }).evaluate(outline), name).not.toBe(none);
  }
  await page.mouse.move(640, 500);
  await page.goBack();
  const flash = undo(page).locator('.flash');
  await expect.poll(() => flash.evaluate(outline)).not.toBe(none);
  await expect.poll(() => flash.evaluate(outline)).toBe(none);
});
