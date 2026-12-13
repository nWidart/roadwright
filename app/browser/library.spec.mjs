import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test, expect } from './fixtures.mjs';
import { hamletSave } from '../test/hamlet.mjs';
import { saves } from './saves.mjs';

test('town library, playtests and recovery', { tag: '@library' }, async ({ page, game }, info) => {
  test.setTimeout(180_000);
  const { read, run, all } = saves(page);
  const go = (query = '') => game.reloads(() => page.goto('/' + (query || '?play')));
  const library = page.locator('#library');
  const name = page.locator('#town-name');
  const status = page.locator('#town-status');
  const preview = page.locator('#town-preview');
  const confirm = page.locator('#town-confirm');
  const cancel = page.locator('#town-cancel');
  const save = page.locator('#town-save');
  const list = page.locator('#town-list');
  const names = page.locator('#library:not([inert]) #town-list strong');
  const open = async () => {
    await expect(page.locator('#towns')).toBeVisible();
    await page.locator('#towns').click();
    await expect(library).toBeVisible();
    await expect(name).toBeFocused();
  };
  const playtest = async level => {
    await page.keyboard.press('Backquote');
    await game.command('playtest ' + level);
    await expect(confirm).toBeVisible({ timeout: 12_000 });
    await expect(page.locator('#dev-console')).toBeHidden();
    await expect(confirm).toHaveText('Start playtest');
    await expect(preview).toContainText('$3,000');
    await expect(page.locator('#town-action')).toContainText('Level ' + level);
    await expect(name).toBeHidden();
    await expect(page.locator('#town-saves')).toBeHidden();
  };
  // Simulate room for the save itself but none for the active key.
  const failActivation = async button => {
    await page.evaluate(() => {
      window.write = IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put = function(...args) {
        if (this.name === 'meta') throw new DOMException('Full', 'QuotaExceededError');
        return window.write.apply(this, args);
      };
    });
    await button.click();
    await expect(status).toContainText('space');
    await page.evaluate(() => { IDBObjectStore.prototype.put = window.write; });
  };

  const file = await test.step('Migrate the old town, save a copy and export West', async () => {
    const legacy = hamletSave('west');
    await page.evaluate(data => localStorage.setItem('roadwright.town', data), legacy);
    await go();
    await page.locator('#pause').click();
    await open();
    expect(JSON.parse(await read()).game).toBe(JSON.parse(legacy).game);
    expect(await page.evaluate(() => localStorage.getItem('roadwright.town'))).toBeNull();
    await page.keyboard.insertText('West');
    await save.click();
    await expect(status).toContainText('Saved');
    await expect(preview).toContainText('KB');
    const west = JSON.parse(await read());
    expect(west.name).toBe('West');
    await page.locator('#town-copy').click();
    await name.fill('East');
    await save.click();
    await expect(names).toHaveText(['East']);
    await expect(status).toHaveText(/Open.*East/);
    const download = page.waitForEvent('download');
    await page.locator('#town-export').click();
    const exported = await download;
    expect(exported.suggestedFilename()).toBe('West.json');
    const path = join(process.env.ROADWRIGHT_OUTPUT ?? info.outputDir, 'West.json');
    await exported.saveAs(path);
    const town = JSON.parse(await readFile(path, 'utf8'));
    expect(town.game).toBe(west.game);
    return town;
  });

  await test.step('Preview playtests and switch to Alderhaven', async () => {
    const before = await all();
    await expect(library).not.toContainText('Playtest');
    await page.locator('#town-close').click();
    await page.keyboard.press('Backquote');
    expect(await game.command('playtest 3')).toMatch(/5.*10.*18.*25.*100/);
    await expect(library).toBeHidden();
    await page.evaluate(() => {
      window.realWorker = window.Worker;
      window.Worker = class { constructor() { throw new Error('offline'); } };
    });
    await game.command('playtest 5');
    await page.evaluate(() => { window.Worker = window.realWorker; });
    await expect(page.locator('#town-action')).toContainText('Could not load Level 5');
    await expect(page.locator('#town-saves')).toBeHidden();
    await expect(name).toBeHidden();
    await cancel.click();
    expect(await all()).toEqual(before);
    for (const level of [5, 10, 18, 25, 100]) {
      await playtest(level);
      await expect(preview).toContainText('West');
      if (level === 100) await game.shot('playtest');
      await cancel.click();
      await expect(library).toBeHidden();
      expect(await all()).toEqual(before);
    }
    await playtest(100);
    await expect(confirm).toBeFocused();
    await failActivation(confirm);
    expect(await all()).toEqual(before);
    await game.reloads(() => confirm.click());
    await expect(page.locator('#glance-people')).toContainText('5663 people');
    await page.locator('#pause').click();
    await game.shot('alderhaven');
    // Zooming out from a fitted city must not bring the camera closer.
    await game.wheelAt({ x: 600, y: 350 }, 600);
    await game.settle();
    await open();
    await expect(name).toHaveValue('Alderhaven');
    await save.click();
    await expect(status).toContainText('Saved');
    const zoom = JSON.parse(await read(await read('roadwright.active'))).camera.zoom;
    expect(zoom).toBeLessThan(0.2);
    await expect(names).toHaveText(['East', 'West']);
    await game.reloads(() => list.getByRole('button', { name: 'Open West' }).click());
    await expect(page.locator('#glance-people')).toContainText('15 people');
    await page.locator('#pause').click();
    await open();
    await list.getByRole('button', { name: 'Remove Alderhaven' }).click();
    await confirm.click();
    await expect(names).toHaveText(['East']);
  });

  const north = await test.step('Validate imports and reopen North', async () => {
    const choose = async data => {
      await page.locator('#town-file').setInputFiles({
        name: 'town.json', mimeType: 'application/json', buffer: Buffer.from(data),
      });
      await expect(library).not.toHaveAttribute('aria-busy', { timeout: 12_000 });
    };
    const beforeImport = await all();
    for (const bad of ['{', { ...file, map: -1 }, { ...file, camera: { x: 1 } }, { ...file, game: 'AAAA' },
      { ...file, people: 1 }, { ...file, name: 7 }, { ...file, game: '???' },
      { ...file, game: file.game.slice(0, -8) + 'AAAAAAAA' }]) {
      await choose(typeof bad === 'string' ? bad : JSON.stringify(bad));
      await expect(confirm).toBeHidden();
      await expect(status).toContainText('could not');
      expect(await all()).toEqual(beforeImport);
    }
    await choose(JSON.stringify(file));
    await expect(confirm).toBeVisible();
    await expect(preview).toContainText('15 people');
    await expect(name).not.toHaveValue('West');
    await game.shot('import');
    await cancel.click();
    expect(await all()).toEqual(beforeImport);
    await choose(JSON.stringify(file));
    await name.fill('East');
    await confirm.click();
    await expect(status).toContainText('already');
    expect(await all()).toEqual(beforeImport);
    await name.fill('North');
    await confirm.click();
    await expect(names).toHaveText(['East', 'North']);
    expect(await read()).toBe(beforeImport['roadwright.town']);
    for (const width of [1024, 1280, 1440]) {
      await page.setViewportSize({ width, height: width === 1024 ? 768 : 850 });
      await game.settle();
      await game.shot('towns-' + width);
      expect(await library.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    }
    await game.reloads(() => list.getByRole('button', { name: 'Open North' }).click());
    const slot = await read('roadwright.active');
    expect(JSON.parse(await read(slot)).game).toBe(file.game);
    await game.reloads(() => page.reload());
    await open();
    await expect(name).toHaveValue('North');
    await expect(names).toHaveText(['East', 'West']);
    expect(JSON.parse(await read(slot)).game).not.toBe(file.game);
    return slot;
  });

  await test.step('Protect linked maps and changed saves', async () => {
    await go('?seed=42');
    const kept = await all();
    await playtest(18);
    await expect(preview).toContainText('unsaved');
    await expect(cancel).toBeFocused();
    await cancel.click();
    expect(await all()).toEqual(kept);
    await open();
    const removeEast = list.getByRole('button', { name: 'Remove East' });
    await list.getByRole('button', { name: 'Open East' }).click();
    await cancel.click();
    expect(await all()).toEqual(kept);
    await name.fill('River');
    await failActivation(save);
    expect(await all()).toEqual(kept);
    await expect(page).toHaveURL('/?seed=42');
    await save.click();
    await expect(page).toHaveURL('/?play');
    await expect(names).toHaveText(['East', 'North', 'West']);
    await game.reloads(() => list.getByRole('button', { name: 'Open West' }).click());
    await expect(page.locator('#glance-people')).toContainText('15');
    await open();
    await expect(names).toHaveText(['East', 'North', 'River']);
    // A stale dialog cannot delete a town that has changed in another tab.
    await removeEast.click();
    await run("const east = (await get(towns.getAll())).find(s => s.name === 'East'); towns.put({...east, revision: 'changed'})");
    await confirm.click();
    await expect(status).toContainText('changed');
    await cancel.click();
    await expect(page.locator('#town-saves')).toBeVisible();
    await expect(names).toHaveText(['East', 'North', 'River']);
    await page.locator('#town-copy').click();
    await name.fill('With full local storage');
    await page.evaluate(() => {
      for (const size of [65536, 1024, 16]) {
        try { for (;;) localStorage.setItem('fill' + localStorage.length, 'x'.repeat(size)); } catch {}
      }
    });
    await save.click();
    await expect(status).toContainText('Saved');
    await expect(names).toHaveText(['East', 'North', 'River', 'With full local storage']);
    await page.evaluate(() => Object.keys(localStorage).filter(key => key.startsWith('fill')).forEach(key => localStorage.removeItem(key)));
    await list.getByRole('button', { name: 'Remove With full local storage' }).click();
    await confirm.click();
    await expect(names).toHaveCount(3);
    await removeEast.click();
    await cancel.click();
    await expect(page.locator('#town-saves')).toBeVisible();
    await expect(names).toHaveText(['East', 'North', 'River']);
    await removeEast.click();
    await confirm.click();
    await expect(names).toHaveText(['North', 'River']);
    await page.keyboard.press('Escape');
    await expect(library).toBeHidden();
    await expect(page.locator('#towns')).toBeFocused();
  });

  await test.step('Recover after a crash or blocked storage', async () => {
    await go('?seed=1');
    await run(`meta.put('${north}', 'active')`);
    await page.evaluate(key => localStorage.setItem(key + '.opening', '1'), north);
    await go();
    await expect(page.locator('#keep-retry')).toBeVisible();
    await open();
    await list.locator('.town-open').last().click();
    await game.reloads(() => confirm.click());
    await expect(page.locator('#keep-retry')).toBeHidden();
    expect(await page.evaluate(key => localStorage.getItem(key + '.opening'), north)).toBe('1');
    await go('?seed=2');
    await page.evaluate(() => {
      IDBObjectStore.prototype.getAll = () => { throw new DOMException('Denied', 'SecurityError'); };
    });
    await open();
    await expect(status).toContainText('unavailable');
    await expect(page.locator('#town-export')).toBeVisible();
  });
});

for (const [level, people] of [[10, 275], [25, 951]]) {
  test(`playtest ${level} renders the running city`, { tag: '@library' }, async ({ page, game }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.keyboard.press('Backquote');
    await game.command('playtest ' + level);
    await game.reloads(() => page.getByRole('button', { name: 'Start playtest' }).click());
    await expect(page.locator('#glance-people')).toContainText(people + ' people');
    await game.frames(12);
    await page.locator('#pause').click();
    expect(await game.budget()).toBeGreaterThan(2900);
    expect(await game.budget()).toBeLessThan(3100);
    await game.shot('level-' + level);
  });
}
