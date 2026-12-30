import { expect, test } from '@playwright/test';
import { startServer, type Server } from './server';

let server: Server;
test.beforeAll(async () => {
  server = await startServer('poly-mini');
});
test.afterAll(() => server.close());

const till = 'typescript:web.till';

// `web/till.ts` calls `run` outside any function.
test('the calls an opened file makes itself start at its circle', async ({ page }) => {
  await page.goto(server.url);
  const map = page.getByTestId('canvas');
  await page.getByRole('searchbox').fill('till/run');
  await page.locator(`[data-testid="list"] [data-node-id="${till}/run"]`).click();
  await expect(page.getByTestId('callers')).toContainText('outside any function');

  // In a view of functions only, there is no circle for them to start at.
  await page.getByRole('button', { name: 'Show on the map' }).click();
  await expect(map).toHaveAttribute('data-nodes', '2');
  await expect(map).toHaveAttribute('data-ring-calls', '0');

  await page.getByTestId('callers').getByRole('button').click();
  await expect(page.getByTestId('called-outside-any-function').getByRole('button')).toHaveText(['run']);
  await page.getByRole('button', { name: 'Open in place' }).click();
  await expect(map).toHaveAttribute('data-ring-calls', '1');
  await page.getByRole('searchbox').fill('');
  await expect(page.locator('.outline button')).toHaveText(['Till.ring', 'run']);
  await page.locator(`.outline [data-node-id="${till}/run"]`).click();
  await page.getByRole('button', { name: 'Impact', exact: true }).click();
  await expect(map).toHaveAttribute('data-lit', new RegExp(`${till}( |$)`));
});
