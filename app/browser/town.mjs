import { expect } from './fixtures.mjs';
import { LANES } from './letter-towns.mjs';
export const STARTING_BUDGET = 6000;
export const costShown = said => Number(/\[\$([\d,]+)\]/.exec(said)?.[1].replace(/,/g, ''));

// Only one of the panels on the right can be open at a time.
export async function panels(page) {
  const open = page.locator(':is(#inspector, #building-panel, #junction-panel, #phases):visible');
  await expect(open.nth(1)).toBeHidden();
  return (await open.count()) ? '#' + (await open.first().getAttribute('id')) : null;
}

export async function flipFreeBuild(page, game) {
  const stats = page.locator('#stats-button');
  if (!(await page.locator('#stats').isVisible())) await stats.click();
  await game.settle();
  await page.locator('#free-build').click();
  await game.settle();
  await stats.click();
}

export async function pickBuilding(page, game, kind, model = 1) {
  if ((await game.toolInHand()) !== 'build') await page.keyboard.press('KeyB');
  await page.locator(`#build-kinds input[value="${kind}"]`).dispatchEvent('click');
  await page.keyboard.press(`Digit${model}`);
}

export async function roadGroup(page, group) {
  const selected = page.locator(`#road-groups [data-name="${group}"]:visible input:checked`);
  for (let tries = 0; tries < 4 && !(await selected.count()); tries++) await page.keyboard.press('KeyR');
  await expect(selected).toBeChecked();
}

export async function buildLanes(page, game, map) {
  const { toolInHand, command } = game;
  const { click, SHIFT, frame } = map;
  await page.keyboard.press('Backquote');
  await command('free on');
  await command('unlock');
  await page.keyboard.press('Backquote');
  // The lanes of the letter towns, drawn straight with Shift held. Each
  // starts on open ground, and all but the first end on a lane laid
  // before them.
  for (const [from, to] of LANES) {
    if ((await toolInHand()) !== 'road') await page.keyboard.press('KeyR');
    await page.evaluate(() => (document.querySelector('#announce').textContent = ''));
    await click(...from, SHIFT);
    await click(...to, SHIFT);
    await expect(page.locator('#announce'), `a lane goes up from ${from} to ${to}`).toHaveText(/^Road built/);
    await page.keyboard.press('Escape');
  }
  await page.keyboard.press('KeyV');
  await frame();
}
export const lane = share => [140 + 70 * share + 16, 500 - 165 * share + 4];
export const homes = [];
for (let share = 0.2; share <= 0.97; share += 0.01) homes.push(lane(share));

export async function populate(page, game, map) {
  const { click, drag, focus, grid, frame } = map;

  await buildLanes(page, game, map);
  await focus(215, 470, -250);
  await pickBuilding(page, game, 2);
  await click(268, 565);
  await pickBuilding(page, game, 0, 2);

  // A row of homes up the east side of the north lane.
  await drag(homes);
  await page.keyboard.press('KeyV');
  await frame();
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyG');
  await grid([430, 380], [560, 380], [560, 520]);
  await page.keyboard.press('KeyG');
  await page.keyboard.press('KeyV');
}
