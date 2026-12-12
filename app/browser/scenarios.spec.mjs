import { test, expect } from './fixtures.mjs';

test('a completed river crossing survives other scenarios and sandbox play', { tag: '@scenarios' }, async ({ page, game }) => {
  test.setTimeout(90_000);
  const mission = page.locator('#mission-card');
  const mapLink = page.locator('#map-link');
  const expectRiver = async () => {
    await expect(mapLink).toHaveText('River crossing');
    await expect(mission).toContainText('Level 2');
  };
  const street = async (width, mapHeight, points) => {
    await page.locator('#guide-action').click();
    // The camera leaves 350 px for the cards and 70 and 150 above and below.
    const zoom = (768 - 70 - 150) / (mapHeight + 200);
    for (const [dx, dy] of points) {
      await page.mouse.click((width + 350) / 2 + dx * zoom, 344 + dy * zoom);
    }
    await page.keyboard.press('Escape');
  };

  for (const [width, name, goal] of [
    [1024, 'river', 'across the river'],
    [1280, 'freight', 'deliveries'],
    [1440, 'peak', 'on time today'],
  ]) {
    await test.step(`Pick ${name} at ${width}px`, async () => {
      await page.setViewportSize({ width, height: 768 });
      await game.settle();
      const picker = page.locator('#scenario-button');
      await expect(picker).toBeVisible();
      await picker.click();
      await expect(page.locator('#scenarios')).toBeVisible();
      await game.rewritten();
      const clock = page.locator('#clock-time');
      const before = await clock.innerText();
      await page.keyboard.press('KeyR');
      // Observe a full interval in which the running clock would advance.
      await page.waitForTimeout(1200);
      await expect(clock).toHaveText(before);
      await expect(page.locator('#road-curve-bar')).toBeHidden();
      await game.shot('picker-' + width);
      await page.keyboard.press('Escape');
      await expect(page.locator('#scenarios')).toBeHidden();
      await picker.click();
      await game.reloads(() => page.locator(`#scenarios a[href="?scenario=${name}"]`).click());
      await expect(mission).toContainText(goal);
      await expect(mapLink).toHaveJSProperty('search', '?scenario=' + name);
      await game.shot(name + '-' + width);
    });

    if (name === 'freight') {
      await street(width, 320, [[-95, -110], [275, -110]]);
      await expect(page.locator('#keep-this')).toBeVisible({ timeout: 3000 });
    }
    if (name === 'river') {
      await street(width, 260, [[-120, 0], [120, 0]]);
      await expect(page).toHaveURL(url => !url.search, { timeout: 3000 });
      await game.speed(8);
      const completion = page.locator('#level-up-modal');
      await expect(completion).toHaveJSProperty('open', true, { timeout: 30_000 });
      await game.shot('river-complete');
      await expect(completion.locator('.lu-kicker')).toContainText('River crossing');
      await page.locator('#lu-continue').click();
      await page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
      await game.reloads(() => page.reload());
      await expectRiver();
    }
  }

  await game.reloads(() => page.goto('/?scenario=unknown'));
  await expectRiver();
  const toggleSandbox = async () => {
    await page.locator('#sandbox-button').click();
    await game.reloads(() => page.locator('#sandbox-dialog button[value="yes"]').click());
  };
  await toggleSandbox();
  await expect(mapLink).toHaveText('River crossing');
  await expect(mission).toBeHidden();
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  await toggleSandbox();
  await expectRiver();
  await game.reloads(() => page.goto('/?seed=42'));
  await expect(mapLink).toHaveText('Map 42');
  await expect(mission).toContainText('across two blocks');
});
