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

test('players can read the policies offline and return to the menu @town', async ({ page, context }) => {
  await page.goto('/');
  await expect(page.locator('#offline-ready')).toBeVisible();
  await context.setOffline(true);
  for (const width of [1280, 320]) {
    await page.setViewportSize({ width, height: 720 });
    for (const [path, name] of [['privacy', 'Privacy policy'], ['terms', 'Terms of service']]) {
      const link = page.getByRole('link', { name });
      await expect(link).toBeVisible();
      await link.click();
      await expect(page).toHaveURL(new RegExp('/' + path + '/$'));
      await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
      const contact = page.locator('a[href^="mailto:"]');
      await expect(contact).toBeVisible();
      expect(await contact.getAttribute('href')).toBe('mailto:' + await contact.innerText());
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      await page.getByRole('link', { name: 'Back to game' }).click();
      await expect(page.locator('#new-game')).toBeVisible();
    }
  }
});
