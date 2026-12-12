import { test as base, expect } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { openHamletPage } from '../../tools/browser.mjs';
import { hamletMap } from './map.mjs';

export { expect };
export const test = base.extend({
  game: async ({ page }, use, info) => {
    const dir = process.env.ROADWRIGHT_OUTPUT ?? info.outputDir;
    if (process.env.ROADWRIGHT_SHOTS) await mkdir(dir, { recursive: true });
    const game = await openHamletPage(page, process.env.ROADWRIGHT_SHOTS ? dir : null);
    await use(game);
    expect.soft(game.problems, 'Browser errors and warnings').toEqual([]);
  },
  map: async ({ page, game }, use) => {
    await use(hamletMap(page, game));
  },
});
