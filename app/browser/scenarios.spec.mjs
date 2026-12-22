import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { hamlet } from '../test/hamlet.mjs';

test('the Level 2 mission shows yesterday’s on-time workers', { tag: '@scenarios' }, async ({ page, game }) => {
  const sim = hamlet('branch');
  for (let i = 0; i < 12000 && sim.city_level() === 1; i++) sim.step();
  expect(sim.city_level()).toBe(2);
  expect(sim.build_place(105, 410, 0)).toBe(true);
  sim.build_end();
  for (let i = 0; i < 10000; i++) sim.step();
  const [, workers, onTime] = sim.last_day();
  const save = JSON.stringify({ map: 'hamlet', camera: null, people: sim.progress()[0], game: Buffer.from(sim.save()).toString('base64') });
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), save);
  await game.reloads(() => page.goto('/?play'));
  const row = page.locator('#mission-card .m-row').filter({ hasText: '40% of workers on time' });
  await expect(row.locator('.m-val')).toHaveText(`${onTime}/${workers} yesterday`);
  await game.shot('level-two-punctuality');
});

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
      await page.goto('/');
      const picker = page.locator('#new-game');
      await picker.click();
      await expect(page.locator('#scenarios')).toBeVisible();
      await expect(page.locator('canvas')).toHaveCount(0);
      await game.shot('picker-' + width);
      await page.keyboard.press('Escape');
      await expect(page.locator('#scenarios')).toBeHidden();
      await picker.click();
      await game.reloads(() => page.locator(`#scenarios a[href="?scenario=${name}&new"]`).click());
      await expect(mission).toContainText(goal);
      await expect(mapLink).toHaveJSProperty('search', '?scenario=' + name);
      await game.shot(name + '-' + width);
    });

    if (name === 'freight') {
      await street(width, 320, [[-95, -110], [275, -110]]);
      await expect(page.locator('#keep-this')).toBeHidden();
    }
    if (name === 'river') {
      await street(width, 260, [[-120, 0], [120, 0]]);
      await expect(page).toHaveURL(url => url.search === '?play', { timeout: 3000 });
      await expect(page.locator('#guide-action')).toContainText('Route open');
      await page.locator('#undo').click();
      await expect(page.locator('#guide-action')).toContainText('Connect the two banks');
      await page.locator('#redo').click();
      await expect(page.locator('#guide-action')).toContainText('Route open');
      const goals = page.locator('#mission-toggle');
      if (await goals.getAttribute('aria-expanded') !== 'true') await goals.click();
      const upcoming = (await page.locator('.m-unlocks span').textContent()).split(', ');
      expect(upcoming).toContain('Two-lane roundabout');
      await page.locator('#towns').click();
      await expect(page.locator('#town-preview')).toContainText('River crossing');
      await page.locator('#town-name').fill('Bridge town');
      await page.locator('#town-save').click();
      await expect(page.locator('#town-status')).toContainText('Saved');
      await page.locator('#town-close').click();
      await game.speed(8);
      const completion = page.locator('#level-up-modal');
      await expect(completion).toHaveJSProperty('open', true, { timeout: 30_000 });
      await expect(page.locator('#lu-unlocks li')).toHaveText(upcoming);
      await game.shot('river-complete');
      await expect(completion.locator('.lu-kicker')).toContainText('River crossing');
      await completion.getByRole('button', { name: 'Two-lane roundabout' }).click();
      await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'layout');
      await expect(page.locator('input[name=layout]:checked')).toHaveValue('2');
      await page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
      await game.reloads(() => page.reload());
      await expectRiver();
    }
  }

  await page.goto('/');
  await page.locator('#load-game').click();
  await expect(page.locator('#town-list li').filter({ hasText: 'Bridge town' })).toContainText('River crossing');
  await page.locator('#town-close').click();
  // Older saves only kept the scenario id inside the simulation.
  await saves(page).run(`
    for (const town of await get(towns.getAll())) {
      delete town.scenario;
      await get(towns.put(town));
    }`);
  await page.locator('#load-game').click();
  for (const label of ['River crossing', 'Freight district', 'Morning peak']) {
    await expect(page.locator('#town-list li small').filter({ hasText: label })).toHaveCount(1);
  }
  await game.reloads(() => page.getByRole('button', { name: 'Open Bridge town' }).click());
  await expectRiver();
  const toggleSandbox = async () => {
    await page.locator('#settings-button').click();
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

test('follow the first river worker and use the reward', { tag: '@scenarios' }, async ({ page, game }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1024, height: 768 });
  await game.reloads(() => page.goto('/?scenario=river&new'));
  await page.locator('#guide-action').click();
  for (const x of [-120, 120]) await page.mouse.click(687 + x * 548 / 460, 344);
  await page.keyboard.press('Escape');
  const mission = page.locator('#mission-card');
  await expect(mission).toContainText('0/6');
  await game.shot('bridge-open');
  await game.speed(2);
  await mission.getByRole('button', { name: 'Follow worker' }).click();
  await expect(page.locator('#follow')).toHaveAttribute('aria-pressed', 'true');
  await game.shot('worker', 4400);
  await page.locator('#inspector-close').click();
  // Use the real Fast button. The accelerated test clock can skip the
  // whole first arrival between two HUD refreshes while recording video.
  await page.locator('input[name=speed][value="4"]').evaluate(input => input.click());
  await page.waitForFunction(() => document.querySelector('#mission-card .m-badge')?.textContent === '1/6 arrived',
    undefined, { timeout: 30000 });
  await game.speed(2);
  await game.shot('first-arrival');
  await game.speed(8);
  await expect(page.locator('#level-up-modal')).toBeVisible({ timeout: 30000 });
  await expect(page.locator('#day-card')).toBeHidden();
  await expect(page.locator('#level-up-modal')).toContainText('40% of workers on time');
  await game.shot('new-tools');
  await page.locator('#lu-buildings button').first().click();
  await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'build');
});
