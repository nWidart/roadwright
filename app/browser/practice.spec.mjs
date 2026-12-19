import { test, expect } from './fixtures.mjs';
import { saves, full, restore } from './saves.mjs';
import { Sim } from '../test/hamlet.mjs';

test('practice on a saved street and return to the original', { tag: '@library' }, async ({ game, page, map }) => {
  test.setTimeout(90_000);
  const { all } = saves(page);
  const menu = page.locator('#towns');
  const copy = page.locator('#town-practice');
  const save = page.locator('#town-save');
  const name = page.locator('#town-name');
  await page.locator('#pause').click();
  await page.keyboard.press('r');
  await map.click(90, 425);
  await map.click(460, 425);
  await page.keyboard.press('Escape');
  await game.shot('practice-street');
  await menu.click();
  await name.fill('West');
  await save.click();
  await expect(page.locator('#town-status')).toContainText('Saved');
  await game.shot('practice-menu');
  for (const free of [true, false]) {
    await copy.click();
    await page.locator('#practice-free').setChecked(free);
    await name.fill(free ? 'West practice' : 'West on a budget');
    await game.shot(free ? 'practice-free' : 'practice-paid');
    await game.reloads(() => save.click());
    await expect(page.locator('#mission-card')).toBeHidden();
    const files = await all();
    const active = files['roadwright.active'];
    expect(active).not.toBe('roadwright.town');
    const load = key => Sim.load(Buffer.from(JSON.parse(files[key]).game, 'base64'));
    const original = load('roadwright.town');
    const practice = load(active);
    try {
      expect(original.deck_enabled()).toBe(true);
      expect(original.roads().length).toBeGreaterThan(0);
      expect(practice.roads()).toEqual(original.roads());
      expect(practice.deck_enabled()).toBe(false);
      expect(practice.free_build()).toBe(free);
      expect(practice.unlocked_tiles().length).toBeGreaterThan(original.unlocked_tiles().length);
      if (!free) expect(practice.budget()).toBe(original.budget());
    } finally {
      original.free();
      practice.free();
    }
    await page.keyboard.press('r');
    await game.shot(free ? 'practice-open' : 'practice-costs');
    if (free) {
      // The fitted street runs through the centre of the map between the bars.
      await page.mouse.click(640, 318);
      await page.mouse.click(640, 180);
      await page.keyboard.press('Escape');
      const undo = page.locator('#undo');
      await expect(undo).toHaveAttribute('aria-disabled', 'false');
      await game.shot('practice-extension');
      await page.keyboard.press('y');
      await expect(undo).toHaveAttribute('aria-disabled', 'true');
      await page.keyboard.press('Control+z');
      await page.mouse.click(400, 318);
      await page.mouse.click(800, 318);
      await expect(page.locator('.bus-stop')).toHaveCount(2);
      await undo.click();
      await expect(page.locator('.bus-stop')).toHaveCount(1);
      await game.shot('practice-stops');
      await page.locator('#redo').click();
      await expect(page.locator('.bus-stop')).toHaveCount(2);
      await page.locator('#bus-panel').getByRole('button', { name: 'Cancel', exact: true }).click();
      await expect(undo).toHaveAttribute('aria-disabled', 'false');
    }
    await menu.click();
    await expect(page.locator('#town-goals')).toBeHidden();
    if (free) await game.shot('practice-return');
    await game.reloads(() => page.getByRole('button', { name: 'Open West', exact: true }).click());
    await expect(page.locator('#mission-card')).toBeVisible();
    if (free) {
      const after = await all();
      const roads = key => {
        const sim = Sim.load(Buffer.from(JSON.parse(after[key]).game, 'base64'));
        try { return sim.roads().length; } finally { sim.free(); }
      };
      expect(roads(active)).toBeGreaterThan(roads('roadwright.town'));
    }
    await menu.click();
    await expect(name).toHaveValue('West');
  }
});

test('cancel practice or recover from a failed save on a narrow screen', { tag: '@library' }, async ({ game, page }) => {
  const { all, run } = saves(page);
  const copy = page.locator('#town-practice');
  const name = page.locator('#town-name');
  const save = page.locator('#town-save');
  await page.setViewportSize({ width: 320, height: 700 });
  await page.locator('#towns').click();
  await expect(copy).toBeHidden();
  await name.fill('West');
  await save.click();
  await expect(page.locator('#town-status')).toContainText('Saved');
  await copy.click();
  await expect(page.locator('#practice-free')).toBeChecked();
  await expect(page.locator('#town-preview')).toContainText('West');
  await page.locator('#town-cancel').click();
  await expect(name).toHaveValue('West');
  await copy.click();
  await name.fill(' west ');
  await save.click();
  await expect(page.locator('#town-status')).toContainText('already in use');
  await name.fill('West practice');
  const before = await all();
  await run(full);
  await save.click();
  await expect(page.locator('#town-status')).toContainText('space');
  expect(await all()).toEqual(before);
  await run(restore);
  await page.locator('#town-cancel').click();
  await page.locator('#town-sandbox').click();
  await expect(page.locator('#sandbox-dialog')).toContainText('tab');
  await page.keyboard.press('Escape');
  await expect(page.locator('#mission-card')).toBeVisible();
  expect(await all()).toEqual(before);
});
