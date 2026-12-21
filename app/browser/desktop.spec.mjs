import { test, expect } from './fixtures.mjs';
import { hamletSave } from '../test/hamlet.mjs';
import { saves } from './saves.mjs';

const widths = [1024, 1280, 1440];

// Check each frame throughout the pause, even if the display later returns to its old value.
async function staysStill(locator, duration) {
  const unchanged = await locator.evaluate(async (el, ms) => {
    const before = el.textContent;
    const end = performance.now() + ms;
    while (performance.now() < end) {
      await new Promise(requestAnimationFrame);
      if (el.textContent !== before) return false;
    }
    return true;
  }, duration);
  expect(unchanged).toBe(true);
}

async function loadSave(page, game, layout) {
  // Leave the active town before replacing its autosave.
  await game.reloads(() => page.goto('/?seed=1'));
  await saves(page).clear();
  await page.evaluate(json => {
    localStorage.clear();
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', json);
  }, hamletSave(layout));
  await game.reloads(() => page.goto('/?play'));
  await expect(page.locator('#glance-people')).toContainText('15');
}

test('first guidance, empty history and reshape undo', { tag: '@desktop' }, async ({ page, game, map }) => {
  await expect(page.locator('.m-dot.done')).toHaveCount(0);
  await expect(page.locator('#guide-action')).toContainText('street');
  await expect(page.locator('#deck-tray')).toBeHidden();
  await game.shot('first');
  await page.locator('#stats-button').click();
  await page.locator('#history-button').press('Space');
  const history = page.locator('#town-history');
  await expect(history).toBeVisible();
  await expect(history).toContainText('No completed trips');
  await expect(history).toContainText('No residents');
  await game.shot('history-empty');
  await page.keyboard.press('Escape');
  await expect(page.locator('#stats-button')).toBeFocused();
  await page.locator('#guide-action').click();
  await expect(page.locator('#road-curve-bar')).toBeVisible();
  await game.shot('road');
  await page.locator('#guide-close').click();
  await expect(page.locator('#guide')).toBeHidden();
  await page.locator('#mission-toggle').click();
  await expect(page.locator('.m-list')).toBeHidden();
  await page.locator('#mission-toggle').click();
  await page.keyboard.press('KeyB');
  await expect(page.locator('#deck-tray')).toBeVisible();
  await game.shot('build');
  await page.keyboard.press('F2');
  await expect(page.locator('#tools')).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(page.locator('#tools')).toBeVisible();
  await page.keyboard.press('KeyR');
  await map.click(90, 425);
  await map.click(460, 425);
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyK');
  await expect(page.locator('input[value="reshape"]')).toBeChecked();
  await game.rewritten();
  const before = await game.budget();
  await map.click(275, 425);
  await page.mouse.move(670, 410);
  await game.settle();
  await game.shot('reshape');
  await map.click(275, 540);
  await expect.poll(game.budget).toBeLessThan(before);
  await page.keyboard.press('Control+KeyZ');
  await expect.poll(game.budget).toBe(before);
});

test('Help searches current shortcuts and preserves the road tool', { tag: '@desktop' }, async ({ page, game }) => {
  const button = page.locator('#reference-button');
  const search = page.locator('#reference-search');
  const rows = page.locator('#reference-results li');
  const results = rows.locator('strong');
  await page.locator('#guide-action').click();
  await page.locator('#guide-close').click();
  // Merely switching tools should leave the instructions available.
  for (let use = 0; use < 3; use++) {
    await page.keyboard.press('KeyV');
    await page.keyboard.press('KeyR');
  }
  await expect(page.locator('#help')).toBeVisible();
  await button.press('Enter');
  await expect(search).toBeFocused();
  await game.shot('reference');
  await search.fill('Shift');
  await expect(results).toContainText(['Fast pan', 'Straight road']);
  await game.shot('reference-shift');
  await search.fill('  LaNe   slip ');
  await expect(results).toHaveText(['Slip lane']);
  await search.fill('traffic overlays');
  const overlays = await page.locator('label:has(input[name=overlay]:not([value=none]))').allTextContents();
  expect(overlays.length).toBeGreaterThan(0);
  await expect.poll(() => results.allTextContents()).toEqual(expect.arrayContaining(overlays.map(label => label.trim())));
  await page.keyboard.press('ArrowDown');
  await expect(rows.first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(rows.nth(1)).toBeFocused();
  await page.keyboard.press('End');
  await expect(rows.last()).toBeFocused();
  await game.shot('reference-overlays');
  await page.keyboard.press('Shift+Tab');
  await expect(search).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(rows.last()).toBeFocused();
  await page.keyboard.press('Home');
  await expect(rows.first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await expect(search).toBeFocused();
  await search.fill('zzzz');
  await expect(results).toHaveCount(0);
  await expect(page.locator('#reference-empty')).toBeVisible();
  await expect(page.locator('#reference-browse')).toBeHidden();
  await game.shot('reference-empty');
  await search.fill('alt');
  await expect(results).toContainText(['Temporary snap']);
  await search.fill('service schedule');
  await expect(results).toHaveText(['Service schedule']);
  await search.fill('advanced roads');
  await expect(results).toHaveText([
    'Grid', 'Parallel', 'Upgrade', 'Add lane', 'Bus lane', 'Bus turns and stops', 'Reshape',
  ]);
  await game.shot('reference-roads');
  await page.keyboard.press('KeyB');
  await page.keyboard.press('Shift+Slash');
  await page.keyboard.press('Escape');
  await expect(page.locator('#reference')).toBeHidden();
  await expect(button).toBeFocused();
  await expect(page.locator('#road-curve-bar')).toBeVisible();
  await expect(page.locator('#guide')).toBeHidden();
  await expect(page.locator('#help')).toBeVisible();

  // Change the shortcut label between opens, just as a remap would.
  const mode = page.locator('#road-modes label:has(input[value=reshape])');
  const original = await mode.getAttribute('data-key');
  await mode.evaluate(el => { el.dataset.key = 'Q'; });
  await button.click();
  await expect(search).toHaveValue('');
  await search.fill('q');
  await expect(results).toHaveText(['Reshape']);
  await expect(page.locator('#reference-results kbd')).toHaveText('Q');
  await game.shot('reference-key');
  await page.locator('#reference-close').click();
  await expect(page.locator('#reference')).toBeHidden();
  await expect(button).toBeFocused();
  await mode.evaluate((el, key) => { el.dataset.key = key; }, original);
  await page.keyboard.press('Shift+Slash');
  await expect(search).toBeFocused();
  await expect(page.locator('#guide')).toBeHidden();
  await page.locator('#hints').click();
  await expect(page.locator('#reference')).toBeHidden();
  await expect(page.locator('#guide')).toBeVisible();
  await expect(page.locator('#help')).toBeVisible();
  await page.locator('#guide-close').click();
});

test('Shift doubles camera speed only while held', { tag: '@desktop' }, async ({ page, game }) => {
  await page.clock.install();
  await loadSave(page, game, 'west');
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 1000));
  await page.clock.runFor(32);
  // The pin moves with the map, rounded to the nearest pixel.
  const pin = page.locator('.letter-pin');
  const x = () => pin.evaluate(el => parseFloat(el.style.translate));
  async function distance() {
    const start = await x();
    await page.clock.runFor(64);
    return start - await x();
  }

  await page.keyboard.down('KeyD');
  const normal = await distance();
  await page.keyboard.down('Shift');
  const fast = await distance();
  await page.keyboard.up('Shift');
  const restored = await distance();
  await page.keyboard.up('KeyD');
  expect(normal).toBeGreaterThan(0);
  expect(Math.abs(fast - 2 * normal)).toBeLessThanOrEqual(2);
  expect(Math.abs(restored - normal)).toBeLessThanOrEqual(1);
});

test('demolish an inspected home and keep bulldozing', { tag: ['@desktop', '@demolition'] }, async ({ page, game }) => {
  await page.setViewportSize({ width: 1280, height: 773 });
  await loadSave(page, game, 'west');
  const home = () => page.mouse.click(487, 380);
  const demolish = page.getByRole('button', { name: 'Demolish this building' });
  const preview = page.locator('#edit-preview');
  await home();
  await expect(demolish).toBeVisible();
  await game.shot('demolish-inspector');
  await demolish.click();
  await expect(preview).toContainText('Residents');
  await expect(preview).toContainText('Free');
  await game.shot('demolish-preview');
  await preview.getByText('Cancel').click();
  await expect(demolish).toBeVisible();
  await expect(page.locator('button[data-tool="look"]')).toHaveAttribute('aria-pressed', 'true');
  await demolish.click();
  await preview.getByText('Apply').click();
  await expect(page.locator('button[data-tool="bulldoze"]')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#glance-people')).toContainText('12');
  await game.shot('demolish-done');
  await page.keyboard.press('Control+KeyZ');
  await expect(page.locator('#glance-people')).toContainText('12');
  await page.mouse.move(487, 380);
  await expect.poll(game.chips).toContain('Remove');
  await expect.poll(game.chips).toContain('Free');
  await game.shot('demolish-undo');
  await page.mouse.move(1050, 345);
  await expect.poll(game.chips).toContain('9 buildings will lose road access');
  await game.shot('demolish-access');
  // A dab on the plot must not cut the street beside it.
  await page.keyboard.press('Digit3');
  await home();
  await expect(page.locator('#redo')).toHaveAttribute('aria-disabled', 'false');
  await page.keyboard.press('Digit1');
  await home();
  await page.mouse.move(487, 380);
  await expect(page.locator('#redo')).toHaveAttribute('aria-disabled', 'true');
  await page.locator('button[data-tool=look]').click();
  await page.mouse.click(1050, 345);
  await page.locator('#road-properties').getByText('Remove road').click();
  await expect(preview).toContainText('will lose road access');
  await game.shot('demolish-road');
  await preview.getByText('Cancel').click();
});

test('a touch previews one piece before removal', { tag: '@desktop' }, async ({ page, game }) => {
  await page.setViewportSize({ width: 1280, height: 773 });
  await loadSave(page, game, 'west');
  await page.locator('button[data-tool=bulldoze]').click();
  const preview = page.locator('#edit-preview');
  const tap = async (x, y) => {
    await game.cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await game.cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  };
  await tap(487, 380);
  await expect(preview).toContainText('Free');
  await preview.getByText('Cancel').click();
  await expect(page.locator('#glance-people')).toContainText('15');
  await tap(1050, 345);
  await expect(preview).toContainText('will lose road access');
  await preview.getByText('Cancel').click();
  await tap(487, 380);
  await preview.getByText('Apply').click();
  await expect(page.locator('#glance-people')).toContainText('12');
  await expect(page.locator('button[data-tool=bulldoze]')).toHaveAttribute('aria-pressed', 'true');
});

test('inspect a stranded household, letters and history', { tag: '@desktop' }, async ({ page, game }) => {
  test.setTimeout(90_000);
  // These screen coordinates refer to the fitted camera of the saved town.
  await page.setViewportSize({ width: 1280, height: 773 });
  await loadSave(page, game, 'west');
  const building = page.locator('#building-panel');
  await page.mouse.click(487, 380);
  await expect(building).toBeVisible();
  await page.locator('.bp-move').click();
  await page.mouse.move(487, 315);
  await game.settle();
  await game.shot('move');
  await page.keyboard.press('Escape');
  await expect(building).toBeVisible();
  await page.locator('.bp-move').click();
  await page.mouse.click(487, 315);
  await expect(building).toBeVisible();
  await page.keyboard.press('Control+KeyZ');
  await page.locator('.bp-close').click();
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Trip access').click();
  await page.mouse.click(487, 380);
  await expect(building).toBeVisible();
  await expect(page.locator('#overlay-choices')).toBeHidden();
  await page.locator('.bp-close').click();
  await expect(page.locator('#overlay-key')).toBeVisible();
  await page.locator('#overlay-button').click();
  for (const layer of ['usage', 'noise', 'air', 'access', 'none']) {
    await page.locator(`#overlay-choices label:has(input[value="${layer}"])`).click();
    await expect(page.locator('#overlay-key')).toBeVisible({ visible: layer !== 'none' });
    if (layer === 'access') {
      const blocked = page.locator('#overlay-key button').filter({ hasText: 'Blocked' });
      await expect(blocked.locator('strong')).not.toHaveText('0');
      await blocked.click();
      await game.shot('access');
    }
    await expect(page.locator('#overlay-choices')).toBeVisible();
  }
  await page.locator('#overlay-button').click();
  await page.mouse.click(1050, 345);
  await expect(page.locator('#inspector-name')).toContainText('Road traffic');
  await game.shot('road-traffic');
  await page.keyboard.press('Escape');
  await page.locator('#stats-button').click();
  await expect(page.locator('#milestone')).toContainText('Level 1');
  await expect(page.locator('#milestone')).not.toContainText('of 2 people');
  await expect(page.locator('#drives')).toContainText('deliveries');
  await expect(page.locator('#growth-sum')).toContainText('Targets');
  await game.shot('stats');
  await page.locator('#new-map').click({ trial: true });
  await page.locator('#stats-button').click();
  await page.locator('#settings-button').click();
  await page.locator('#ui-scale').selectOption('1.1');
  await page.locator('#settings-close').click();
  const blocked = page.locator('[aria-label="Show No route"]');
  await blocked.click();
  await expect(building).toBeVisible();
  await expect(page.locator('#bp-needs')).toContainText('No route');
  const resize = async width => {
    await page.setViewportSize({ width, height: width === 1024 ? 768 : 850 });
    await game.settle();
  };
  for (const width of widths) {
    await resize(width);
    await blocked.click();
    await game.settle();
    await game.shot('panel-' + width);
    const help = page.locator('#reference-button');
    const time = await page.locator('#time').boundingBox();
    expect((await help.boundingBox()).x).toBeGreaterThan(time.x + time.width);
    await help.click();
    await expect(page.locator('#reference')).toBeInViewport({ ratio: 1 });
    expect(await page.locator('#reference-results').evaluate(list =>
      list.clientWidth === list.scrollWidth && list.clientHeight > 0)).toBe(true);
    await game.shot('reference-' + width);
    await page.locator('#reference-close').click();
    await expect(building).toBeInViewport({ ratio: 1 });
    const panel = await building.boundingBox();
    const card = await page.locator('#mission-card').boundingBox();
    const actions = await page.locator('#map-actions').boundingBox();
    expect(panel.x).toBeGreaterThan(card.x + card.width);
    expect(panel.y).toBeGreaterThan(actions.y + actions.height);
  }
  await page.locator('.bp-tab:last-child').click();
  await page.locator('.bp-person button').first().click();
  await page.locator('#follow').click();
  await expect(page.locator('#follow')).toHaveAttribute('aria-pressed', 'true');
  await game.shot('resident');
  await page.locator('#inspector-back').click();
  await expect(page.locator('#bp-people')).toBeVisible();
  await page.locator('.bp-close').click();
  for (const width of widths) {
    await resize(width);
    await page.locator('#letters-button').click();
    await expect(page.locator('#letters-button')).toHaveText('1 letter');
    const story = page.locator('#inspector-text');
    for (const phrase of ['one-way', 'shop', 'No road']) await expect(story).toContainText(phrase);
    await expect(story).not.toContainText('quick drives');
    await game.settle();
    const pin = page.locator('.letter-pin[aria-pressed=true]');
    const inspector = page.locator('#inspector');
    await expect(pin).toBeInViewport({ ratio: 1 });
    await expect(inspector).toBeInViewport({ ratio: 1 });
    const box = await pin.boundingBox();
    const card = await page.locator('#mission-card').boundingBox();
    expect(box.x).toBeGreaterThan(card.x + card.width);
    expect(box.x + box.width).toBeLessThan((await inspector.boundingBox()).x);
    expect(box.y).toBeGreaterThan(0);
    expect(box.y + box.height).toBeLessThan(page.viewportSize().height);
    await game.shot('story-' + width);
    await page.keyboard.press('Escape');
  }
  await page.locator('#stats-button').click();
  await page.locator('#history-button').click();
  const history = page.locator('#town-history');
  await expect(history.locator(':scope > strong')).toContainText('Day 6, 06:00');
  await expect(history.locator(':scope > strong')).not.toContainText('Day 1,');
  // Watch every update, including the ones between Playwright assertions.
  await history.evaluate(panel => {
    window.historyAhead = false;
    window.historyObserver = new MutationObserver(() => {
      const end = panel.querySelector(':scope > strong').textContent.split(' – ').at(-1);
      const now = document.querySelector('#clock-day').textContent + ', ' + document.querySelector('#clock-time').textContent;
      if (end > now) window.historyAhead = true;
    });
    window.historyObserver.observe(panel, { childList: true });
  });
  await game.speed(8);
  await expect(history).toContainText('Day 7,', { timeout: 12_000 });
  await page.locator('#pause').click();
  await staysStill(history, 600);
  expect(await page.evaluate(() => {
    window.historyObserver.disconnect();
    return window.historyAhead;
  })).toBe(false);
  await expect(history.locator('[role=img][aria-label] svg path')).toHaveCount(4);
  expect(await history.locator('.money path').evaluate(path => path.getBBox().height)).toBeGreaterThan(0);
  for (const width of widths) {
    await resize(width);
    await game.shot('history-' + width);
    expect(await history.evaluate(panel => panel.scrollWidth <= panel.clientWidth &&
      panel.getBoundingClientRect().bottom <= document.querySelector('#left').getBoundingClientRect().bottom)).toBe(true);
  }
  await page.locator('#overview-button').click();
  await expect(page.locator('#new-map')).toBeVisible();
});

for (const via of ['continue', 'escape']) {
  test(`reward dismissed by ${via} restores game speed`, { tag: '@desktop' }, async ({ page, game }) => {
    await page.setViewportSize({ width: 1440, height: 850 });
    await loadSave(page, game, 'branch');
    await game.speed(8);
    const reward = page.locator('#level-up-modal');
    const clock = page.locator('#clock');
    await expect(reward).toBeVisible();
    const before = await clock.textContent();
    await staysStill(clock, 750);
    await game.shot('reward-' + via);
    if (via === 'continue') await page.locator('#lu-continue').click();
    else await page.keyboard.press('Escape');
    await expect(reward).toBeHidden();
    await expect(clock).not.toHaveText(before, { timeout: 2500 });
    await expect(page.locator('input[name=speed]:checked')).toHaveValue('8');

    // Reopen the real dialog while the player has already paused.
    const pause = page.locator('#pause');
    await pause.click();
    await expect(pause).toHaveAttribute('aria-pressed', 'true');
    await game.rewritten();
    const frozen = await clock.textContent();
    await reward.evaluate(dialog => dialog.showModal());
    await expect(reward).toBeVisible();
    await page.locator('#lu-continue').click();
    await staysStill(clock, 750);
    await expect(reward).toBeHidden();
    await expect(pause).toHaveAttribute('aria-pressed', 'true');
    expect(await clock.textContent()).toBe(frozen);
  });
}

test('expand from the reward, level goals and regional map', { tag: '@desktop' }, async ({ page, game }) => {
  await loadSave(page, game, 'branch');
  await game.speed(8);
  const reward = page.locator('#level-up-modal');
  await expect(reward).toBeVisible();
  await expect(page.locator('#day-card')).toBeHidden();
  const centers = await reward.locator('.lu-pill').evaluateAll(pills => pills.map(pill => {
    const range = document.createRange();
    range.selectNodeContents(pill);
    const rect = range.getBoundingClientRect();
    return rect.top + rect.height / 2;
  }));
  expect(Math.abs(centers[0] - centers[1])).toBeLessThanOrEqual(1);
  for (const selector of ['.lu-icon', 'strong']) {
    const offsets = await reward.locator('.lu-bcard').evaluateAll((cards, selector) => {
      return cards.map(card => card.querySelector(selector).getBoundingClientRect().left - card.getBoundingClientRect().left);
    }, selector);
    expect(new Set(offsets).size, selector + ' left inset').toBe(1);
  }
  const home = reward.locator('.lu-bcard strong').filter({ hasText: 'Medium residential' });
  await expect(home).toBeVisible();
  expect(await home.evaluate(el => {
    // Check the wider level 3 count in this level 2 town.
    const sample = el.cloneNode();
    sample.textContent = 'Medium residential ×4';
    el.after(sample);
    const range = document.createRange();
    range.selectNodeContents(sample);
    const lines = range.getClientRects().length;
    sample.remove();
    return lines;
  })).toBe(1);
  await game.shot('tile-reward');
  await reward.getByRole('button', { name: /Expand map/ }).click();
  await page.locator('#pause').click();
  const tiles = page.locator('#tiles-button');
  await expect(tiles).toHaveAttribute('aria-pressed', 'true');
  await game.shot('tile-choice');
  await tiles.click();
  const goals = page.locator('#mission-goals');
  if (!await goals.isVisible()) await page.locator('#mission-toggle').click();
  await expect(goals.getByText('Review traffic')).toHaveCount(0);
  await goals.getByRole('button', { name: /Map tiles/ }).click();
  await expect(tiles).toHaveAttribute('aria-pressed', 'true');
  await tiles.click();
  await page.locator('#open-areas').click();
  await game.shot('tile-region');
  await page.locator('#areas').getByRole('button', { name: /Map tiles/ }).click();
  await expect(page.locator('#areas')).toBeHidden();
  await expect(tiles).toHaveAttribute('aria-pressed', 'true');
  await page.locator('.tile-unlock-pin:enabled').first().click();
  await expect(page.locator('#tiles-badge')).toBeHidden();
  await expect(page.locator('.tile-unlock-pin:enabled')).toHaveCount(0);
});

test('plan a second town from a tile reward without spending it', { tag: '@desktop' }, async ({ page, game }) => {
  await loadSave(page, game, 'branch');
  await game.speed(8);
  const reward = page.locator('#level-up-modal');
  await expect(reward).toBeVisible();
  await game.shot('plan-reward');
  await reward.getByRole('button', { name: 'Plan a second town' }).click();
  await expect(reward).toBeHidden();
  const areas = page.locator('#areas');
  await expect(areas.getByRole('heading', { name: 'Plan a second town' })).toBeVisible();
  await expect(areas.getByRole('button', { name: 'Map tiles · 1 token' })).toBeVisible();
  await game.shot('plan-open');
});
