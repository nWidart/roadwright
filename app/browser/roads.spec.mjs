import { freeHamlet } from './hamlet.mjs';
import { test, expect } from './fixtures.mjs';
import { panels, flipFreeBuild, roadGroup, buildLanes, populate } from './town.mjs';

const quick = process.env.ROADWRIGHT_MODE === 'quick';

test.describe.configure({ timeout: 120_000 });

test('Grid, parallel roads and alignment guides', { tag: '@town' }, async ({ page, game, map }) => {
  const { shot, chips } = game;
  const { click, move, grid } = map;

  await buildLanes(page, game, map);
  // The road tool's grid and parallel modes, and its guide lines.
  await page.keyboard.press('KeyR');
  // Before the first click, line up with the east end of the main street.
  const east = [125 / Math.hypot(125, 30), 30 / Math.hypot(125, 30)];
  const ahead = [400 + east[0] * 110 + 3, 500 + east[1] * 110 - 3];
  await move(...ahead);
  await shot('tools-0-start-guide');
  const canvas = page.locator('canvas[data-tool="road"]');
  await expect(canvas).toHaveCSS('cursor', 'crosshair');
  await page.keyboard.down('Alt');
  await move(...ahead);
  await expect(canvas).toHaveCSS('cursor', /url\(/);
  await page.keyboard.up('Alt');
  await panels(page);
  await page.locator('#road-options label:has(input[value="2"])').first().hover();
  await expect(page.locator('#tip')).toBeVisible();
  await shot('strip-road-tip');
  await page.locator('#road-options label:has(input[value="1"])').first().hover();
  await move(430, 380);
  await page.keyboard.press('KeyG');
  const gridTip = await page.evaluate(
    () => document.querySelector('input[name="road-mode"][value="grid"]').parentElement.dataset.stat,
  );
  expect.soft(/click/i.test(gridTip) && !/drag/i.test(gridTip), 'the Grid tooltip describes its clicks').toBeTruthy();
  await move(430, 380);
  await grid([430, 380], [560, 380], [560, 520], false);
  expect.soft(await chips(), 'a grid laid out over 130 m has 2 blocks').toMatch(/\[2 blocks\]/);
  await shot('tools-1-grid');
  await click(560, 520);
  await expect.soft(page.locator('#announce'), 'the third click builds the grid').toHaveText('Grid built');
  await move(600, 380);
  await shot('tools-2-grid-built');
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('Control+KeyY');
  await page.keyboard.press('KeyP');
  await move(200, 520);
  await shot('tools-3-parallel');
  await click(200, 520);
  await move(120, 640);
  await shot('tools-4-parallel-built');

  // A grid of one-way roads: the streets inside it are one-way, every
  // other one running the other way, and the roads round it two-way.
  await page.keyboard.press('KeyG');
  await page.locator('#road-groups input[value="1"]').dispatchEvent('click');
  await grid([-60, 380], [40, 380], [40, 480]);
  await move(-20, 330);
  await shot('tools-5-one-way-grid');
  await page.locator('#road-groups input[value="0"]').dispatchEvent('click');
  await page.keyboard.press('KeyG');
  // Back to single roads: one drawn towards the line on from the main
  // street's east end sticks to it. The east end of the main street
  // heads along its last piece, from (275, 470) to (400, 500).
  await click(520, 640);
  await move(...ahead);
  await shot('tools-6-guide');
  await page.keyboard.press('Escape');
});

test('Bends, loops and a held radius', { tag: '@town' }, async ({ page, game, map }) => {
  const { shot, chips } = game;
  const { click, move, zoomAt, ALT } = map;

  await buildLanes(page, game, map);
  await page.keyboard.press('KeyR');
  // A round loop: from the end of a street, with the pointer behind it,
  // one click builds three quarters of a circle, as more than one piece
  // of road, and one undo takes it all away.
  /** How long the chips say the road is, or the piece under the bulldozer, m. */
  const lengthSaid = said => Number(/\[(?:Remove )?(\d+) m/.exec(said)?.[1]);
  // Drawn as big smooth curves: the curve mode that a new game starts in
  // draws a short rounded turn and a straight leg instead, with no radius
  // held. It stays on through the slip roads below. Alt is held, so that
  // nothing snaps and the loop is where the clicks put it.
  await page.locator('input[name="road-curve"][value="1"]').dispatchEvent('click');
  await click(450, 640, ALT);
  await click(500, 640, ALT);
  await move(470, 670, ALT);
  const loop = await chips();
  const [, loopRadius, loopTurn] = (/\[Radius (\d+) m, (\d+)°\]/.exec(loop) ?? []).map(Number);
  expect.soft(loopTurn, 'a road bends round past a half circle to a pointer behind its start').toBeGreaterThan(180);
  await shot('tools-7-loop');
  await click(470, 670, ALT);
  await page.keyboard.press('Escape');

  // Close in, to see that it is round, with no bump where two pieces meet.
  await zoomAt(512, 716, -600);
  await move(560, 620);
  await shot('tools-8-loop-built');
  // A quarter of the way round the circle the loop is on.
  const quarter = [500 + loopRadius, 640 + loopRadius];
  await page.keyboard.press('KeyX');
  await move(...quarter);
  const piece = await chips();
  expect
    .soft(
      lengthSaid(piece) > 0 && lengthSaid(piece) < lengthSaid(loop) / 2,
      'a loop is built as more than one piece of road',
    )
    .toBeTruthy();
  await page.keyboard.press('Control+KeyZ');
  await move(quarter[0] + 1, quarter[1]);
  expect.soft(!(await chips()).includes('Remove'), 'one undo takes the whole loop away').toBeTruthy();
  // The street it started from goes too, to leave the land as it was.
  await page.keyboard.press('Control+KeyZ');
  // A radius held with H: the road that carries on from a street is the
  // arc of that radius, on the side of the pointer. The note and the tool
  // bar say the radius, and the keys and the buttons beside the toggle
  // change it. It stays held until H lets go of it. Drawn close in, on the
  // open ground beside where the loop was.
  const HOLD = [350, 600];
  await page.keyboard.press('KeyR');
  await click(HOLD[0], HOLD[1]);
  await click(HOLD[0] + 30, HOLD[1]);
  await page.keyboard.press('KeyH');
  await expect(page.locator('#hold')).toHaveAttribute('aria-pressed', 'true');
  await move(HOLD[0] + 60, HOLD[1] + 25);
  const heldChips = await chips();
  const heldBar = await page.locator('#hold-radius').textContent();
  const heldHelp = await page.locator('#help').textContent();
  await page.locator('#hold').first().hover();
  await expect(page.locator('#tip')).toBeVisible();
  await move(HOLD[0] + 60, HOLD[1] + 25);
  await shot('hold-1-preview');
  await page.keyboard.press('BracketRight');
  await page.keyboard.press('BracketRight');
  const larger = `${await page.locator('#hold-radius').textContent()} ${await chips()}`;
  await page.keyboard.press('BracketLeft');
  const stepBack = await page.locator('#hold-radius').textContent();
  await page.locator('#hold-less').first().click();
  await move(HOLD[0] + 60, HOLD[1] + 25);
  const smaller = `${await page.locator('#hold-radius').textContent()} ${await chips()}`;
  await page.locator('#hold-more').first().click();
  await move(HOLD[0] + 22, HOLD[1] + 68);
  const round = await chips();
  await shot('hold-2-round');
  await click(HOLD[0] + 22, HOLD[1] + 68);
  await page.keyboard.press('Escape');
  await expect(page.locator('#hold')).toHaveAttribute('aria-pressed', 'true');
  await move(HOLD[0] - 20, HOLD[1] - 20);
  await shot('hold-3-built');
  await page.keyboard.press('KeyH');
  await expect(page.locator('#hold')).toHaveAttribute('aria-pressed', 'false');
  // The land as it was, and the bulldozer in hand again.
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('KeyX');
  expect.soft(heldBar, 'H holds a radius of 30 m the first time, and the tool bar says it').toBe('30 m');
  expect
    .soft(heldChips, 'a road that carries on with a radius held says that radius and its turn in the note')
    .toMatch(/\[Radius 30 m, \d+°\]/);
  expect.soft(heldHelp, 'the help of the road tool names the keys of the hold').toMatch(/H: .*\[ \]: /);
  expect
    .soft(larger.startsWith('40 m') && larger.includes('[Radius 40 m,'), '] makes the radius held larger by a step')
    .toBeTruthy();
  expect
    .soft(
      stepBack === '35 m' && smaller.startsWith('30 m') && smaller.includes('[Radius 30 m,'),
      '[ and the minus button make the radius held smaller by a step',
    )
    .toBeTruthy();
  expect.soft(round, 'the plus button makes the radius held larger by a step').toMatch(/\[Radius 35 m, \d+°\]/);
  await zoomAt(512, 716, 600);
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
});

test('Traffic growth and street upgrades', { tag: '@town' }, async ({ page, game, map }) => {
  const { shot, chips, playFor } = game;
  const { click, move, focus } = map;
  const pointer = page.mouse;
  const along = (points, steps = 12) =>
    points.slice(1).flatMap(([x, y], index) => {
      const [fromX, fromY] = points[index];
      return Array.from({ length: steps }, (_, step) => [
        fromX + ((x - fromX) * (step + 1)) / steps,
        fromY + ((y - fromY) * (step + 1)) / steps,
      ]);
    });

  await populate(page, game, map);

  // Let the town grow into its new jobs.
  await playFor(8, quick ? 4000 : 15000);
  // Half a day on, drivers have tried the roads built today.
  await shot('new-roads-tried');
  if (!quick) await playFor(8, 30000);

  // The upgrade mode of the road tool: roads that are there changed to the
  // kind chosen by a drag along them.
  const mainStreet = along([
    [150, 498],
    [275, 470],
    [392, 495],
  ]);
  await roadGroup(page, 'Two-way');
  await page.keyboard.press('KeyU');
  await page.keyboard.press('Digit5');
  await move(200, 488);

  // With free build off for a moment, the upgrade shows what it costs: the
  // difference between the street and the avenue.
  await flipFreeBuild(page, game);
  await move(558, 445);
  expect.soft(await chips(), 'an upgrade shows what it costs, or that it costs too much').toMatch(/\$/);
  await flipFreeBuild(page, game);
  await move(200, 488);
  // There is no room to move all the homes back. Refuse the entire stroke.
  expect(await chips()).toContain('Buildings in the way');
  await shot('upgrade-1-street-with-homes');
  await map.hold(mainStreet);
  await shot('upgrade-1-avenue-homes-preview');
  await pointer.up();
  await move(240, 440);
  await shot('upgrade-1-avenue-homes-after', 3000);
  await move(200, 488);
  expect(await chips()).toContain('Buildings in the way');

  // Nothing stands beside the grid: its long east side becomes an avenue.
  const gridSide = along(
    [
      [558, 395],
      [558, 505],
    ],
    24,
  );
  await map.hold(gridSide);
  await shot('upgrade-2-avenue-preview');
  await pointer.up();

  // The main street made one-way, west, with its traffic on it.
  await focus(250, 480, -300);
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit4');
  await map.hold(mainStreet.toReversed());
  await shot('upgrade-3-one-way-preview');
  await pointer.up();
  await move(240, 440);
  await shot('upgrade-4-built-with-traffic', 2000);
  await move(200, 487);
  await click(200, 487);
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('Control+KeyZ');
  await move(240, 440);
  await shot('upgrade-5-undone', 1000);
});

test('Highways and motorway restrictions', { tag: '@town' }, async ({ page, game, map }) => {
  const { shot, chips } = game;
  const { click, move, SHIFT } = map;

  await buildLanes(page, game, map);
  // Keep both carriageways above the highway controls.
  await map.rightDrag(map.at(225, 780), { x: map.width / 2, y: 300 });
  // A motorway, one carriageway each way. A country road needs a slip
  // road to join it.
  await page.keyboard.press('KeyR');
  await roadGroup(page, 'Highways');
  await page.keyboard.press('Digit7');
  await page.locator('#highway-direction').getByText('One side').click();
  await expect(page.locator('#flip')).toBeVisible();
  await shot('highways-one-way-menu');
  const outOfTown = [
    ['7', [-150, 780], [600, 780]],
    ['7', [600, 810], [-150, 810]],
  ];
  for (const [road, from, to] of outOfTown) {
    await page.keyboard.press(`Digit${road}`);
    await page.evaluate(() => (document.querySelector('#announce').textContent = ''));
    await click(...from, SHIFT);
    await click(...to, SHIFT);
    await expect(page.locator('#announce'), `an out-of-town road goes up from ${from} to ${to}`).toHaveText(/^Road built/);
    await page.keyboard.press('Escape');
  }
  await page.keyboard.press('Digit4');
  await click(-60, 690, SHIFT);
  await move(-60, 780, SHIFT);
  const blocked = await chips();
  expect
    .soft(
      blocked.startsWith('REFUSED') && blocked.includes('motorway'),
      'explain why the country road cannot join the motorway',
    )
    .toBeTruthy();
  await shot('highways-refused');
  await click(-60, 780, SHIFT);
  expect
    .soft(
      (await page.locator('#announce').textContent()).includes('motorway'),
      'refuse a country road directly onto the motorway',
    )
    .toBeTruthy();
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
  await map.closeUp(-60, 780);
  await shot('highways-one-way');
});

test('Hold radius overrides Short turn and the bus lane key toggles its tool', { tag: '@town' }, async ({ page, game, map }) => {
  await buildLanes(page, game, map);
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Semicolon');
  await expect(page.locator('input[name=road-mode][value=buslane]')).toBeChecked();
  await page.keyboard.press('Semicolon');
  await expect(page.locator('input[name=road-curve][value="0"]')).toBeChecked();
  await map.click(450, 640);
  await map.click(500, 640);
  await page.keyboard.press('KeyH');
  await page.keyboard.press('BracketRight');
  await map.move(550, 715);
  await expect(page.locator('#note')).toContainText('Radius 35 m');
  await game.shot('held-short-turn');
});

test.describe('Road gestures', () => {
  test.use({ hasTouch: true });
  test('the third grid tap shows the blocks before Place spends anything', { tag: '@town' }, async ({ page, game, map }) => {
    const { zoomTo } = await freeHamlet(page, game, map);
    await zoomTo(220, 480, 1.4);
    await page.keyboard.press('KeyG');
    for (const point of [[150, 410], [290, 410], [290, 540]]) {
      await map.touch('touchStart', [point]);
      await map.touch('touchEnd', []);
    }
    await expect(page.locator('#announce')).toContainText('to confirm');
    await expect(page.locator('#note')).toContainText('block');
    await page.locator('#place').tap();
    await expect(page.locator('#announce')).toHaveText('Grid built');
  });
  test('parallel and roundabout touch previews wait for Place', { tag: '@town' }, async ({ page, game, map }) => {
    const { zoomTo, road } = await freeHamlet(page, game, map);
    await zoomTo(220, 480, 1.6);
    await road([[150, 440], [290, 440]]);
    const place = page.locator('#place');
    const stage = async (x, y, built) => {
      await map.touch('touchStart', [[x, y]]);
      await map.touch('touchEnd', []);
      await expect(place).toBeVisible();
      await expect(place).toHaveText('Place');
      await expect(page.locator('#announce')).toContainText('to confirm');
      await place.tap();
      await expect(page.locator('#announce')).toHaveText(built);
    };
    await page.keyboard.press('KeyP');
    await stage(220, 458, 'Road built');
    await page.keyboard.press('KeyI');
    await page.keyboard.press('Digit3');
    await stage(420, 400, 'Roundabout built');
  });
  test('drag to reshape and widen, then confirm a paste', { tag: '@town' }, async ({ page, game, map }) => {
    const { zoomTo, road } = await freeHamlet(page, game, map);
    await zoomTo(220, 480, 1.6);
    await road([[150, 440], [290, 440]]);
    const stroke = async (from, to) => {
      await map.touch('touchStart', [from]);
      await map.touch('touchMove', [to]);
      await map.touch('touchEnd', []);
    };
    await page.keyboard.press('KeyK');
    await stroke([220, 440], [220, 465]);
    await expect(page.locator('#announce')).toHaveText('Road reshaped');
    await page.keyboard.press('Control+z');
    await page.keyboard.press('Quote');
    await stroke([180, 443], [260, 443]);
    await page.locator('#edit-preview').getByText('Apply').tap();
    await expect(page.locator('#announce')).toHaveText('Lane added');
    await page.keyboard.press('Control+z');
    await page.keyboard.press('Control+c');
    await stroke([130, 420], [310, 465]);
    await expect(page.locator('#copy-title')).toHaveText('Paste area');
    await stroke([220, 490], [220, 520]);
    await expect(page.locator('#place')).toHaveText('Paste');
    await expect(page.locator('#announce')).not.toContainText('Pasted');
    await game.shot('touch-paste');
    await page.locator('#place').tap();
    await expect(page.locator('#announce')).toContainText('Pasted');
  });
});

test('a short drag keeps the pin and a raised start shows the snapped level', { tag: '@town' }, async ({ page, game, map }) => {
  const { zoomTo } = await freeHamlet(page, game, map);
  await zoomTo(220, 480, 12);
  await page.keyboard.press('KeyR');
  await map.drag([[220, 480], [220.7, 480]]);
  await expect(page.locator('#announce')).not.toContainText('Too short');
  await expect(page.locator('#note[data-refused]')).toBeHidden();
  await map.click(235, 480);
  await expect(page.locator('#announce')).toHaveText('Road built');
  await page.keyboard.press('Escape');
  await page.keyboard.press('PageUp');
  await map.click(220, 465);
  await map.click(240, 465);
  await expect(page.locator('#announce')).toHaveText('Road built');
  await page.keyboard.press('Escape');
  await page.keyboard.press('PageDown');
  await map.move(240, 465);
  await expect(page.locator('#note')).toContainText('Level 1');
  await map.click(240, 465);
  await expect(page.locator('input[name=road-level][value="1"]')).toBeChecked();
});

test.describe('Aiming roads', () => {
  test.use({ hasTouch: true });
  test('a divided highway starts from its median and can carry on', { tag: '@town' }, async ({ page, game }) => {
    await game.commandOnce('unlock');
    await game.commandOnce('free on');
    await page.keyboard.press('KeyR');
    await roadGroup(page, 'Highways');
    await page.keyboard.press('Digit7');
    await page.locator('#highway-direction input[value="2"]').dispatchEvent('click');
    await page.locator('#aim').tap();
    const place = page.locator('#place');
    await expect(place).toHaveText('Start');
    await expect(page.locator('#road-snap')).toContainText('middle of the highway');
    const marker = await page.locator('#aim-marker').boundingBox();
    await place.tap();
    await page.touchscreen.tap(marker.x + 120, marker.y + 20);
    await place.tap();
    await expect(page.locator('#announce')).toHaveText('Road built');
    await page.locator('#step-back').tap();
    await expect(place).toHaveText('Start');
    await expect(page.locator('#road-snap')).toHaveText('Extend both carriageways');
  });
});
