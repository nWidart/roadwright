import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { saves, full, restore } from './saves.mjs';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

test('keep sandbox roads separate from ordinary, linked and named towns', { tag: '@sandbox' }, async ({ page, game, map }) => {
  test.setTimeout(120_000);
  initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
  const { budget, reloads, shot } = game;
  const { read: saved, run } = saves(page);
  const button = page.locator('#sandbox-button');
  const openSandbox = async () => {
    if (!await page.locator('#settings').isVisible()) await page.locator('#settings-button').click();
    await button.click();
  };
  const dialog = page.locator('#sandbox-dialog');
  const yes = dialog.locator('button[value="yes"]');
  const cancel = dialog.locator('button[value="no"]');
  const confirm = () => reloads(() => yes.click());
  const link = query => reloads(() => page.goto('/?' + query));
  const locked = page.locator('#options input:disabled, input[name=road-level]:disabled');
  const mission = page.locator('#mission-card');
  const keep = page.locator('#keep-this');
  const mapLink = page.locator('#map-link');
  const deck = page.locator('#deck-tray');
  const freeBuild = page.locator('#town-settings');

  const road = async () => {
    await page.keyboard.press('KeyR');
    await map.click(90, 425);
    await map.click(460, 425);
    await page.keyboard.press('Escape');
    await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'false');
  };

  const free = async () => {
    await expect(freeBuild).toHaveJSProperty('hidden', true);
    await expect(page.locator('#towns')).toBeVisible();
    await expect(button).toHaveText('Exit sandbox');
    await expect(page.locator('#glance-budget')).toHaveText('Free build');
    await expect(mission).toBeHidden();
    await expect(page.locator('#guide')).toBeHidden();
    await expect(locked).toHaveCount(0);
    await page.keyboard.press('KeyB');
    await expect(deck).toBeHidden();
    await expect(page.locator('#options')).toBeVisible();
    await page.keyboard.press('KeyV');
  };

  const checkReload = async () => {
    await reloads(() => page.reload());
    await free();
    // Save again to check what the new page actually loaded.
    const snapshot = await page.evaluate(() => {
      window.dispatchEvent(new Event('pagehide'));
      return JSON.parse(sessionStorage.getItem('roadwright.town')).game;
    });
    const sim = Sim.load(Buffer.from(snapshot, 'base64'));
    try {
      expect(sim.roads().length).toBeGreaterThan(0);
      expect(sim.free_build()).toBe(true);
      expect(sim.deck_enabled()).toBe(false);
      expect(sim.unlocked_tiles()).toHaveLength(2 * (2 * sim.tile_info()[4] + 1) ** 2);
    } finally {
      sim.free();
    }
  };

  await openSandbox();
  await expect(dialog).toContainText('free');
  await expect(dialog).toContainText('tab');
  await shot('sandbox-start');
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();
  expect(await saved()).toBeNull();
  await expect(mission).toBeVisible();

  await openSandbox();
  await confirm();
  await free();
  await road();
  await checkReload();
  expect(await saved()).toBeNull();
  await expect(keep).toBeHidden();
  await openSandbox();
  await confirm();
  await expect(mission).toBeVisible();
  await expect.poll(budget).toBeGreaterThan(0);
  await expect(mapLink).toHaveText('The first hamlet');
  await expect(freeBuild).toHaveJSProperty('hidden', false);

  // A failed save must leave the road in place and the dialog open.
  const start = await budget();
  await road();
  await expect.poll(budget).toBeLessThan(start);
  const spent = await budget();
  await expect(locked).not.toHaveCount(0);
  await page.evaluate(full);
  await openSandbox();
  await yes.click();
  await expect(page.locator('#sandbox-error')).toHaveText(/./);
  await expect(dialog).toBeVisible();
  expect(await budget()).toBe(spent);
  await page.evaluate(restore);
  await confirm();
  const town = await saved();
  expect(JSON.parse(town).map).toBe('hamlet');
  await free();
  await road();
  await checkReload();
  await shot('sandbox-reload');
  await openSandbox();
  await cancel.click();
  await expect(button).toBeFocused();
  expect(await saved()).toBe(town);
  await expect(keep).toBeHidden();
  await openSandbox();
  await shot('sandbox-exit');
  await confirm();
  expect(await budget()).toBe(spent);
  await expect(locked).not.toHaveCount(0);
  await expect(mission).toBeVisible();
  await expect(mapLink).toHaveText('The first hamlet');
  await expect(page).toHaveURL(url => url.search === '?play');
  expect(await page.evaluate(() => sessionStorage.getItem('roadwright.town'))).toBeNull();
  await page.keyboard.press('KeyB');
  await expect(deck).toBeVisible();

  // A linked sandbox must leave even a crash marker on the regular town alone.
  await link('seed=3');
  const original = await saved();
  await page.evaluate(() => localStorage.setItem('roadwright.town.opening', '1'));
  await openSandbox();
  await confirm();
  await expect(mapLink).toHaveText('Map 3');
  await free();
  await reloads(() => page.reload());
  await free();
  expect(await saved()).toBe(original);
  expect(await page.evaluate(() => localStorage.getItem('roadwright.town.opening'))).toBe('1');
  await page.evaluate(() => localStorage.removeItem('roadwright.town.opening'));
  await openSandbox();
  await confirm();
  await expect(mapLink).toHaveText('The first hamlet');
  expect(await budget()).toBe(spent);

  await link('map=hamlet');
  await page.evaluate(() => sessionStorage.setItem('roadwright.town', 'broken'));
  await link('map=hamlet&sandbox');
  await road();
  await keep.click();
  await page.locator('#keep-instead button[value="yes"]').click();
  await expect(page.locator('#keep-note')).toHaveJSProperty('hidden', true);
  await checkReload();
  await openSandbox();
  await confirm();

  // Return to a named save when there is no original slot.
  await link('seed=4');
  await run(`const save = await get(towns.get('roadwright.town'));
    towns.put({...save, key: 'roadwright.save.42'});
    meta.put('roadwright.save.42', 'active');
    towns.delete('roadwright.town')`);
  await reloads(() => page.reload());
  await openSandbox();
  await confirm();
  await free();
  await openSandbox();
  await confirm();
  await expect(page).toHaveURL(url => url.search === '?play');
  expect(await saved('roadwright.active')).toBe('roadwright.save.42');
  await expect(mapLink).toHaveText('The first hamlet');
  expect(await budget()).toBe(spent);
  await link('map=hamlet');
  const kept = await saved('roadwright.save.42');
  await road();
  await expect(keep).toBeVisible();
  await openSandbox();
  await expect(yes).toBeHidden();
  await expect(dialog).toContainText('unsaved');
  await cancel.click();
  expect(await saved('roadwright.save.42')).toBe(kept);
  await expect(keep).toBeVisible();

  for (const width of [1024, 1280, 1440]) {
    await page.setViewportSize({ width, height: 768 });
    await shot('sandbox-' + width);
    await openSandbox();
    await expect(dialog).toBeVisible();
    await cancel.click();
  }
});
