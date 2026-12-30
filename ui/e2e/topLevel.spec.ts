import { expect, test } from '@playwright/test';
import { startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const till = 'typescript:web.till';

// `web/till.ts` calls `run` when it loads.
test('top-level code is shown in an opened file, and only there', async ({ page }) => {
  await page.goto(server.url);
  const map = page.getByTestId('canvas');
  await page.getByRole('searchbox').fill('till/run');
  await page.locator(`[data-testid="list"] [data-node-id="${till}/run"]`).click();
  await expect(page.getByTestId('callers')).toContainText('top-level code');

  await page.getByRole('button', { name: 'Show on the map' }).click();
  // `Till.ring`, `run` and the top-level code; `Till.ring` is called by `run`.
  await expect(map).toHaveAttribute('data-nodes', '3');
  await expect(map).toHaveAttribute('data-edges', '2');
  await page.getByRole('button', { name: 'Impact', exact: true }).click();
  await expect(map).toHaveAttribute('data-lit', new RegExp(`${till}/( |$)`));

  // The tree lists functions only.
  await page.getByRole('searchbox').fill('');
  await expect(page.locator('.outline button')).toHaveText(['Till.ring', 'run']);
});
