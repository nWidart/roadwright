import { test, expect } from './fixtures.mjs';

test('road choices describe the selected design without hover', { tag: '@desktop' }, async ({ game, page }) => {
  const caption = page.locator('#caption');
  await page.keyboard.press('r');
  await expect(caption).toBeVisible();
  await expect(caption).toContainText('1+1 lanes');
  await expect(caption).toContainText('km/h');
  await expect(caption).toContainText('Ground');
  await game.commandOnce('unlock');
  await page.keyboard.press('PageUp');
  await expect(caption).toContainText('Level 1');
  await page.keyboard.press('g');
  await expect(caption).toContainText('Grid');
  await expect(caption).not.toContainText('Level 1');
  await page.keyboard.press('g');
  await page.locator('#road-groups').getByText('Highways').click();
  await page.keyboard.press('6');
  await expect(caption).toContainText('3+3 lanes');
  await page.getByText('One side', { exact: true }).click();
  await expect(caption).toContainText('one-way');
  await expect(caption).not.toContainText('3+3');
  await game.settle();
  await expect(page.locator('#highway-direction label:has(:checked)')).toHaveText('One side');
  await game.shot('controls-highway');
});

test.describe('Phone controls', () => {
  test.use({ hasTouch: true, isMobile: true });
  for (const width of [320, 390]) {
    test(`keep the map usable and selections visible at ${width}px`, { tag: '@town' }, async ({ game, page }) => {
      await page.setViewportSize({ width, height: 700 });
      const toggle = page.locator('#mission-toggle');
      await expect(toggle).toHaveAttribute('aria-expanded', 'false');
      await toggle.tap();
      await expect(page.locator('.m-list')).toBeVisible();
      await expect(toggle).toHaveAttribute('aria-expanded', 'true');
      await toggle.press('Enter');
      await expect(toggle).toBeFocused();
      const bounds = selector => page.locator(selector).boundingBox();
      const mapRoom = async () => {
        await game.settle();
        const top = await bounds('#mission-card');
        expect((await bounds('#dock')).y - top.y - top.height).toBeGreaterThan(240);
      };
      await mapRoom();
      await page.locator('#pause').tap();
      await expect(page.locator('#pause')).toHaveAccessibleName('Play');
      for (const selector of ['#towns', '#overlay-button']) {
        await page.locator(selector).tap();
        await page.getByRole('button', { name: 'City goals', exact: true }).tap();
        await expect(toggle).toHaveAttribute('aria-expanded', 'true');
        await expect(toggle).toBeFocused();
        await toggle.tap();
      }
      await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'true');
      await page.locator('#time .choice').first().tap();
      await expect(page.locator('#pause')).toHaveAccessibleName('Pause');
      await game.shot('controls-look-' + width);
      await page.keyboard.press('b');
      const cards = page.locator('.deck-card');
      await expect(cards).toHaveCount(4);
      const icon = await bounds('.deck-card:first-child img');
      expect(icon.width).toBeLessThanOrEqual(36);
      expect((await cards.first().boundingBox()).height).toBeGreaterThanOrEqual(44);
      expect(await cards.evaluateAll(items => new Set(items.map(item => item.offsetTop)).size)).toBe(1);
      for (let i = 0; i < 3; i++) await page.keyboard.press('b');
      await expect(cards.last()).toHaveAttribute('aria-pressed', 'true');
      await expect(cards.last()).toBeInViewport({ ratio: 1 });
      await mapRoom();
      await game.shot('controls-deck-' + width);
      await page.keyboard.press('r');
      await mapRoom();
      await expect(page.locator('#caption')).toContainText('km/h');
      await game.shot('controls-road-' + width);
      await page.locator('#overlay-button').tap();
      await page.locator('#overlay-choices').getByText('Road speed').tap();
      await game.settle();
      const panel = await bounds('#overlay-panel');
      expect(panel.y + panel.height).toBeLessThan((await bounds('#dock')).y);
      await expect(page.locator('#overlay-choices')).toHaveCSS('row-gap', '8px');
      await game.shot('controls-overlay-' + width);
      await page.locator('#overlay-choices').getByText('Off', { exact: true }).tap();
      await page.locator('#overlay-button').tap();
      await page.locator('#touch-road-mode').selectOption('reshape');
      await expect(page.locator('#caption')).toContainText('Reshape');
      await expect(page.locator('#road-modes label:has(:checked)')).toBeInViewport({ ratio: 1 });
      await page.locator('button[data-tool=bulldoze]').tap();
      for (const tile of await page.locator('#bulldoze-modes label').all()) {
        await expect(tile).toBeInViewport({ ratio: 1 });
      }
      await page.locator('#bulldoze-modes').getByText('Clear traffic').tap();
      await expect(page.locator('#caption')).toContainText('Clear traffic');
      await game.shot('controls-clear-' + width);
      await page.locator('#aim').tap();
      await expect(page.locator('#place')).toHaveText('Clear');
      await page.locator('#aim').tap();
      await page.locator('button[data-tool=layout]').tap();
      await game.shot('controls-layouts-' + width);
      await page.getByRole('button', { name: 'Select area' }).tap();
      await expect(page.locator('#copy-take')).toBeDisabled();
      await expect(page.locator('#copy-close')).toBeInViewport({ ratio: 1 });
      await game.shot('controls-copy-' + width);
    });
  }
});

test('menu rows leave room to scan and the header stays reachable', { tag: '@desktop' }, async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await page.goto('/');
  const gap = async selector => {
    const [first, second] = await page.locator(selector).evaluateAll(items =>
      items.slice(0, 2).map(item => item.getBoundingClientRect()));
    return second.top - first.bottom;
  };
  const newGame = page.locator('#new-game');
  await expect(newGame).toBeVisible();
  expect(await gap('#main-menu nav > :visible')).toBeGreaterThanOrEqual(16);
  await newGame.click();
  expect(await gap('#scenario-list a')).toBeGreaterThanOrEqual(12);
  await page.locator('#scenario-list a').last().focus();
  await expect(page.locator('#scenario-list a').last()).toBeInViewport({ ratio: 1 });
  const close = page.getByRole('button', { name: 'Close new game' });
  await expect(close).toBeInViewport({ ratio: 1 });
  await close.click();
  await page.locator('#menu-settings').click();
  await page.locator('#keys-tab').click();
  expect(await gap('#key-tools button')).toBeGreaterThanOrEqual(8);
  await page.locator('#key-game button').last().focus();
  await expect(page.locator('#settings-close')).toBeInViewport({ ratio: 1 });
});

test('undo updates a focused building count in place', { tag: '@desktop' }, async ({ game, page, map }) => {
  await map.frame();
  await page.keyboard.press('r');
  await map.click(90, 425);
  await map.click(460, 425);
  await page.keyboard.press('b');
  await map.click(200, 411);
  const home = page.locator('.deck-card').first();
  await expect(home).toContainText('×4');
  await home.focus();
  await page.keyboard.press('Control+z');
  await expect(home).toContainText('×5');
  await expect(home).toBeFocused();
});

test('keyboard focus uses the same warm edge on the map and menu', { tag: '@desktop' }, async ({ game, page }) => {
  const checkFocus = async control => {
    await expect(control).toBeFocused();
    await expect(control).toHaveCSS('outline-style', 'solid');
    await expect(control).toHaveCSS('outline-color', 'rgb(133, 68, 0)');
  };
  await page.keyboard.press('Tab');
  await checkFocus(page.getByRole('application'));
  await page.goto('/');
  const newGame = page.locator('#new-game');
  await expect(newGame).toBeVisible();
  await page.keyboard.press('Tab');
  await checkFocus(newGame);
  await game.shot('controls-menu-keyboard');
  await newGame.press('Enter');
  await checkFocus(page.getByRole('button', { name: 'Close new game' }));
  await page.keyboard.press('Tab');
  await checkFocus(page.locator('#fresh-map'));
});

test('discover highway tools and switch between junction editing and layouts', { tag: '@desktop' }, async ({ game, page }) => {
  await game.commandOnce('unlock');
  await page.keyboard.press('r');
  await page.locator('#road-groups').getByText('Highways').click();
  const links = page.locator('#highway-links');
  const action = name => links.getByRole('button', { name, exact: true });
  for (const name of ['Add exit', 'Add entrance', 'Slip road', 'Interchanges']) {
    await expect(action(name)).toBeInViewport({ ratio: 1 });
  }
  await game.shot('highway-links', 400);
  for (const ramp of ['exit', 'entrance']) {
    await action('Add ' + ramp).click();
    await expect(page.locator('#dock')).toHaveAttribute('data-guided-ramp');
    await expect(links).toBeHidden();
    await expect(page.locator('#placement-status')).toHaveText(new RegExp(`^${ramp} · `, 'i'));
    await page.locator('#cancel-placement').click();
    await expect(page.locator('#dock')).not.toHaveAttribute('data-guided-ramp');
  }
  await action('Interchanges').click();
  const selected = page.locator('input[name="layout"]:checked');
  await expect(selected).toHaveValue('5');
  await page.keyboard.press('7');
  await expect(selected).toHaveValue('6');
  await page.getByRole('button', { name: 'Edit junctions', exact: true }).click();
  await expect(page.locator('#junction-items')).toBeVisible();
  await game.shot('edit-junctions', 400);
  await page.getByRole('button', { name: 'New layouts', exact: true }).click();
  await expect(selected).toHaveValue('6');
  await page.keyboard.press('5');
  await expect(page.locator('#caption')).toContainText('on the road');
  await game.shot('turn-lanes', 400);
  await page.locator('#towns').click();
  await page.locator('#town-name').fill('Test town');
  await page.locator('#town-save').click();
  await expect(page.locator('#town-status')).toContainText('Saved');
  await game.shot('practice-menu-entry', 400);
  await page.getByRole('button', { name: /All-tools copy.*Practice/ }).click();
  await expect(page.locator('#practice-free')).toBeChecked();
  await expect(page.locator('#town-copy')).toBeHidden();
  await game.shot('practice-entry', 400);
});

test('road keys change elevation without cycling groups or replacing the road', { tag: '@desktop' }, async ({ game, page, map }) => {
  await game.commandOnce('unlock');
  await page.keyboard.down('r');
  const group = page.locator('input[name=road-group]:checked');
  const first = await group.inputValue();
  await page.keyboard.down('r');
  await page.keyboard.up('r');
  await expect(group).toHaveValue(first);
  await page.keyboard.press('5');
  const road = page.locator('input[name=road-type]:checked');
  await expect(road).toHaveAttribute('aria-keyshortcuts', '5');
  await map.click(90, 425);
  await map.move(330, 425);
  for (const key of ['3', '1', '2']) {
    await page.keyboard.press(key);
    await expect(page.locator('input[name=road-level]:checked')).toHaveValue(String(Number(key) - 1));
    await expect(road).toHaveAttribute('aria-keyshortcuts', '5');
    if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(700);
  }
  expect(await game.chips()).toContain('Ground → level 1');
  await game.shot('road-level-keys');
  await page.keyboard.press('r');
  await expect(group).not.toHaveValue(first);
});

test('Layouts skips locked choices and leaves road snapping alone', { tag: '@desktop' }, async ({ game, page }) => {
  for (const key of ['i', 'i', 'i', 'n']) await page.keyboard.press(key);
  await expect(page.locator('input[name=layout]:checked')).toHaveValue('3');
  await page.keyboard.press('r');
  await expect(page.locator('#snap')).toHaveAttribute('aria-pressed', 'true');
});
