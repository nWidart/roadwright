import { test, expect } from '@playwright/test';

test('cloud backup and restore preserve the original town', async ({ page }) => {
  test.skip(process.env.VITE_SUPABASE_URL !== 'https://roadwright-test.supabase.co', 'Needs the test cloud build');
  await page.addInitScript(() => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('sb-roadwright-test-auth-token', JSON.stringify({
      access_token: 'test', refresh_token: 'test', expires_at: Math.floor(Date.now()/1000) + 3600,
      user: { id: 'player', email: 'player@example.com' },
    }));
  });
  const rows = [];
  let town;
  await page.route('https://roadwright-test.supabase.co/**', async route => {
    const request = route.request();
    if (request.url().endsWith('/rpc/town_backups')) return route.fulfill({ json: rows });
    if (request.method() === 'POST') {
      const form = await new Response(request.postDataBuffer(), {
        headers: { 'content-type': request.headers()['content-type'] },
      }).formData();
      town = await form.get('').text();
      rows.push({ path: request.url().split('/towns/')[1], saved_at: new Date().toISOString(),
        details: JSON.parse(form.get('metadata')) });
      return route.fulfill({ json: { Key: rows[0].path } });
    }
    return route.fulfill({ body: town, contentType: 'application/json' });
  });
  await page.goto('/?map=hamlet&new');
  await page.locator('#towns').click();
  await page.locator('#return-menu').click();
  await page.locator('#load-game').click();
  await page.getByRole('button', { name: /^Back up / }).click();
  await expect(page.locator('#cloud')).toContainText('Backed up');
  expect(rows).toHaveLength(1);
  await page.setViewportSize({ width: 390, height: 800 });
  await expect(page.locator('#cloud')).toBeVisible();
  expect(await page.locator('#library').evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
  if (process.env.CLOUD_SHOT) await page.screenshot({path: process.env.CLOUD_SHOT});
  await page.getByRole('button', { name: /^Restore / }).click();
  await page.locator('#town-confirm').click();
  await expect(page.locator('#town-list li')).toHaveCount(2);
  await expect(page.getByRole('button', { name: /^Back up / })).toHaveCount(1);
  expect(rows).toHaveLength(1);
});
