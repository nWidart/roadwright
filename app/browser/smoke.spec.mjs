import { test, expect } from '@playwright/test';

test('the hamlet loads, pauses and selects the road tool', async ({ page }) => {
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/?map=hamlet');
  await expect(page.getByRole('region', { name: 'City level mission' })).toContainText('City Level 1');
  const pause = page.getByRole('button', { name: 'Pause', exact: true });
  await pause.click();
  await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: /Draw a two-way street/ }).click();
  await expect(page.getByRole('application', { name: /Map of a small town/ })).toHaveAttribute('data-tool', 'road');
  expect(errors).toEqual([]);
});
