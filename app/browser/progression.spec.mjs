import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { Sim } from '../test/hamlet.mjs';
import { steps_per_day } from '../src/pkg/sim_wasm.js';
import { developNetwork, seed } from '../../tools/landscape/network-start.mjs';

test('recurring late shifts point to workers after reload', async ({ game, page }) => {
  const town = Sim.generated(seed);
  let snapshot;
  try {
    town.set_generated_play(true);
    const day = steps_per_day();
    developNetwork(town, true, sim => {
      for (let tick = 0; tick < day; tick++) sim.step();
    });
    for (let tick = 0; tick < 2 * day; tick++) {
      if (tick % 50 === 0 && JSON.parse(town.mission_card()).shift_hint) break;
      town.step();
    }
    const hint = JSON.parse(town.mission_card()).shift_hint;
    expect(hint).toBeTruthy();
    const bytes = town.save();
    const copy = Sim.load(bytes);
    try {
      copy.set_generated_play(true);
      expect(JSON.parse(copy.mission_card()).shift_hint).toEqual(hint);
      copy.set_generated_play(false);
      expect(JSON.parse(copy.mission_card()).shift_hint).toBeNull();
    } finally { copy.free(); }
    snapshot = JSON.stringify({ map: seed, camera: { x: 45, y: 0, zoom: 1.5 },
      people: town.glance()[0], game: Buffer.from(bytes).toString('base64') });
  } finally { town.free(); }
  await saves(page).clear();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), snapshot);
  await game.reloads(() => page.goto('/?play'));
  const toggle = page.locator('#mission-toggle');
  if (await toggle.getAttribute('aria-expanded') === 'false') await toggle.press('Enter');
  const pin = page.getByRole('button', { name: 'Show workplace and workers' });
  await expect(pin).toBeVisible();
  await game.shot('shift-hint');
  await pin.press('Enter');
  await expect(page.getByRole('tab', { name: /Workers/ })).toHaveAttribute('aria-selected', 'true');
});
