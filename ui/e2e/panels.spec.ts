import { expect, test, type Page } from '@playwright/test';
import { startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const width = async (page: Page, selector: string) => Math.round((await page.locator(selector).first().boundingBox())?.width ?? 0);

/** Drags a panel's border sideways. */
async function drag(page: Page, name: string, by: number) {
  const box = await page.getByRole('separator', { name }).boundingBox();
  if (!box) throw new Error(`no border ${name}`);
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by, y, { steps: 4 });
  await page.mouse.up();
}

test('dragging a border resizes its panel, and the canvas follows', async ({ page }) => {
  await page.goto(server.url);
  await expect(page.locator('[data-testid="list"] button').first()).toBeVisible();
  const before = { left: await width(page, '.left'), right: await width(page, '.right'), canvas: await width(page, '.canvas canvas') };

  await drag(page, 'Resize the list', 100);
  await drag(page, 'Resize the details', 80);
  expect(await width(page, '.left')).toBe(before.left + 100);
  expect(await width(page, '.right')).toBe(before.right - 80);
  await expect.poll(() => width(page, '.canvas canvas')).toBe(before.canvas - 20);

  await page.reload();
  await expect.poll(() => width(page, '.left')).toBe(before.left + 100);
});

test('the next launch, on another port, has the same widths', async ({ page }) => {
  await page.goto(server.url);
  const before = await width(page, '.left');
  await drag(page, 'Resize the list', 70);
  const next = await startServer('poly-mini');
  try {
    expect(new URL(next.url).port).not.toBe(new URL(server.url).port);
    await page.goto(next.url);
    expect(await width(page, '.left')).toBe(before + 70);
  } finally {
    next.close();
  }
});

test('no panel can be dragged away or over the map', async ({ page }) => {
  await page.goto(server.url);
  await drag(page, 'Resize the list', 2000);
  await drag(page, 'Resize the details', -2000);
  expect(await width(page, '.canvas')).toBeGreaterThanOrEqual(195);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(1280);
  await drag(page, 'Resize the list', -2000);
  await drag(page, 'Resize the details', 2000);
  expect(await width(page, '.left')).toBeGreaterThanOrEqual(150);
  expect(await width(page, '.right')).toBeGreaterThanOrEqual(150);

  await page.setViewportSize({ width: 390, height: 800 });
  await expect(page.getByRole('separator')).toHaveCount(0);
  expect(await width(page, '.left')).toBe(390);
});
