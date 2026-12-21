import { test, expect } from './fixtures.mjs';
import { DESK, PHONE, NARROW } from './browser.mjs';
import { STARTING_BUDGET, costShown, flipFreeBuild, populate } from './town.mjs';

test.describe.configure({ timeout: 120_000 });

test('Clearing traffic, touch gestures and tool hints', { tag: '@town' }, async ({ page, game, map }) => {
  const { cdp, settle, rewritten, shot, toolInHand, playUntil } = game;
  const { camera, drag, touch } = map;

  await populate(page, game, map);
  // The Clear brush takes only the cars and trucks under it off the road,
  // not every car in town: a stroke over open country leaves them all. It
  // waits for some to be out, then pauses, so that no car comes or goes.
  // The tests of the simulation check what it does take.
  const carsOnRoad = async () => Number(/(\d+) cars/.exec(await page.locator('#town').textContent())?.[1] ?? 0);
  expect(await playUntil(() => /[1-9]\d* cars/.test(document.querySelector('#town').textContent), 40_000)).toBe(true);
  await page.locator('#pause').dispatchEvent('click');
  await page.locator('button[data-tool=bulldoze]').click();
  await page.locator('#bulldoze-modes').getByText('Clear traffic').click();
  await expect(page.getByRole('radio', { name: 'Clear traffic' })).toBeChecked();
  // The words of the town catch up a few times a second.
  await rewritten();
  await shot('clear-traffic');
  const carsBefore = await carsOnRoad();
  // Over the hills at the bottom left of the window, in pixels, then on
  // the map.
  const country = [
    [80, 600],
    [300, 600],
    [300, 520],
    [80, 520],
  ];
  await drag(country.map(([x, y]) => [(x - camera.x) / camera.zoom, (y - camera.y) / camera.zoom]));
  await rewritten();
  const carsAfter = await carsOnRoad();
  expect.soft(await toolInHand()).toBe('bulldoze');
  expect
    .soft(carsBefore > 0 && carsAfter === carsBefore, 'a stroke of the Clear brush over open country leaves every car')
    .toBeTruthy();
  await page.keyboard.press('KeyV');
  await page.locator('#pause').dispatchEvent('click');

  // Fingers: a tap builds, and two fingers move the map and build nothing.
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  await page.keyboard.press('KeyB');
  await page.keyboard.press('Digit1');
  await page.evaluate(() => (document.querySelector('#announce').textContent = ''));
  await touch('touchStart', [[60, 530]]);
  await touch('touchStart', [
    [60, 530],
    [120, 560],
  ]);
  for (let step = 1; step <= 8; step++)
    await touch('touchMove', [
      [60 - 2 * step, 530],
      [120 + 2 * step, 560],
    ]);
  await touch('touchEnd', []);
  await expect(page.locator('#announce')).toBeEmpty();

  // A long press on a button shows its tooltip and chooses nothing; a tap
  // chooses. A long press is held until the tooltip shows, or for 2 s.
  const pressOn = async (selector, long) => {
    const box = await page.locator(selector).first().boundingBox();
    const x = box.x + box.width / 2,
      y = box.y + box.height / 2;
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 0 }] });
    if (long) await expect(page.locator('#tip')).toBeVisible();
    const shown = await page.locator('#tip').textContent();
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await settle();
    return shown;
  };
  const second = '#build-models label:has(input[value="1"])';
  const isChosen = () => page.locator(second).locator('input').isChecked();
  const longTip = await pressOn(second, true);
  const longChose = await isChosen();
  expect
    .soft(
      longTip.startsWith('Medium residential') && !longChose,
      'a long press on a tile shows its tooltip and chooses nothing',
    )
    .toBeTruthy();
  await pressOn(second, false);
  const tapChose = await isChosen();
  expect.soft(tapChose, 'a tap on a tile chooses it').toBeTruthy();
  const toolTip = await pressOn('#tools button[data-tool="junction"]', true);
  const toolAfter = await toolInHand();
  expect.soft(toolTip, 'a long press explains the junction tool').toMatch(/^Edit junctions/);
  expect.soft(toolAfter, 'a long press leaves the build tool selected').toBe('build');
  await page.keyboard.press('KeyV');
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: false });
  // Used a few times, a tool says no more; Show hints again brings it back.
  const worn = await page.locator('#help').textContent();
  expect.soft(worn, 'the Look hint is gone after a few uses').toBe('');
  await page.locator('#hints').dispatchEvent('click');
  const back = await page.locator('#help').textContent();
  expect
    .soft(
      back.startsWith('Click a road, car, building or letter') && back === (await page.locator('#announce').textContent()),
      'Show hints again shows and announces the Look hint',
    )
    .toBeTruthy();
  // Inspecting road and junction tools should not dismiss their instructions.
  for (const key of ['KeyI', 'KeyJ', 'KeyX', 'Control+KeyC']) {
    for (let use = 0; use < 4; use++) {
      await page.keyboard.press(key);
      await expect(page.locator('#help')).not.toBeEmpty();
      await page.keyboard.press('KeyV');
    }
  }
  // Browsing modes does not count as building a grid.
  const gridHint = [];
  await page.keyboard.press('KeyR');
  await page.locator('input[name="road-mode"][value="grid"]').dispatchEvent('click');
  for (let use = 1; use <= 4; use++) {
    if (use > 1) await page.keyboard.press('KeyR');
    gridHint.push(await page.locator('#help').textContent());
    await page.keyboard.press('KeyV');
  }
  expect
    .soft(
      gridHint.every(said => said.startsWith('Click corner')),
      'the Grid hint stays until the player builds grids',
    )
    .toBeTruthy();
  await page.keyboard.press('KeyR');
  await page.locator('input[name="road-mode"][value="road"]').dispatchEvent('click');
  const roadHint = await page.locator('#help').textContent();
  expect.soft(roadHint, 'Grid use keeps the single-road drawing hint available').toMatch(/drag.*(?:draw|bend).*road/i);
  expect.soft(roadHint).not.toMatch(/grid|corner 1/i);
  await page.keyboard.press('KeyV');
  await shot('town-6');
});

test('Overlays, town statistics and keyboard panning', { tag: '@town' }, async ({ page, game, map }) => {
  const { frames, settle, picture, shot, NORMAL, playFor, size } = game;
  const { focus, zoomAt } = map;

  await populate(page, game, map);
  // Right up close, for the look of the buildings.
  await focus(200, 470, -700);
  await shot('town-close');
  await focus(275, 560, -1);
  await shot('town-close-2');
  await zoomAt(275, 560, 700);
  await page.locator('input[name="overlay"][value="mood"]').dispatchEvent('click');
  await settle();
  await shot('town-7');
  await page.locator('input[name="overlay"][value="none"]').dispatchEvent('click');

  // Rings over the junctions where drivers lose the most time, and the list
  // of them under the town. A click in the list moves the camera there, so
  // this comes after everything that clicks on the map.
  await zoomAt(210, 470, 500);
  await shot('lost-1-rings-and-list');
  await page.evaluate(() => document.querySelector('#lost-time button')?.click());
  await shot('lost-2-camera-on-the-worst');
  // The buttons are kept while the list changes, so the focus stays.
  await page.evaluate(() => document.querySelector('#lost-time button')?.focus());
  await playFor(8, 3000);

  // The town at a glance opens the rest of its numbers; paused, the map
  // greys and the speed chosen looks off.
  await page.locator('#stats-button').dispatchEvent('click');
  await page.locator('#pause').dispatchEvent('click');
  await settle();
  await shot('hud-1-stats-open-paused');
  // The speed already chosen, picked again, plays.
  await page.locator(`input[name="speed"][value="${NORMAL}"]`).dispatchEvent('click');
  await page.locator('#stats-button').dispatchEvent('click');

  // A phone held upright, with the Build tool in hand.
  await size(PHONE);
  await page.keyboard.press('KeyB');
  await shot('town-8');
  await page.keyboard.press('KeyR');
  await settle();
  await shot('town-9');
  const toolLines = await page.evaluate(
    () =>
      new Set(
        [...document.querySelectorAll('#tools button')]
          .filter(b => b.getClientRects().length)
          .map(b => Math.round(b.getBoundingClientRect().top)),
      ).size,
  );
  expect.soft(toolLines, 'the phone tool bar is one line').toBe(1);
  // On a phone the list of where drivers lose time is with the rest of
  // the town's numbers, and the overlays are behind a button.
  await page.locator('#overlay-button').dispatchEvent('click');
  await shot('hud-2-phone-overlays');
  // The O key goes through the overlays and leaves them open.
  await page.keyboard.press('KeyO');
  await settle();
  await page.locator(`label:has(input[name="overlay"][value="congestion"])`).first().click();
  await settle();
  await expect(page.locator('#overlay-choices')).toBeVisible();
  const panel = await page.locator('#overlay-panel').boundingBox();
  expect(panel.y + panel.height).toBeLessThan((await page.locator('#dock').boundingBox()).y);
  await shot('hud-3-phone-overlay-key');
  await page.locator('#overlay-button').click();
  await page.locator(`input[name="overlay"][value="none"]`).dispatchEvent('click');
  await page.locator('#stats-button').dispatchEvent('click');
  await settle();
  await shot('hud-4-phone-stats-open');
  await page.evaluate(() => document.querySelector('#lost-time button')?.click());
  await settle();
  await shot('lost-3-phone-camera-on-the-worst');

  // Holding D or the right arrow moves the map, with the road tool in hand
  // too. The town is paused, so only the map moving changes the picture.
  await page.evaluate(() => document.activeElement?.blur());
  await page.locator('#pause').dispatchEvent('click');
  await page.keyboard.press('KeyR');
  for (const [held, code] of [
    ['d', 'KeyD'],
    ['ArrowRight', 'ArrowRight'],
  ]) {
    await frames();
    const before = await picture();
    await page.keyboard.press(code, { delay: 300 });
    await frames();
    const moved = before !== (await picture());
    expect.soft(moved, `holding ${held} moves the map`).toBeTruthy();
  }
  await shot('pan-1-phone-after-keys');
  await page.locator('#pause').dispatchEvent('click');
});

test('Daily earnings, phone layout and kept towns', { tag: '@town' }, async ({ page, game, map }) => {
  const { cdp, settle, rewritten, shot, chips, budget, nextCard, size, reloads } = game;
  const { camera } = map;
  const pointer = page.mouse;
  const isPaused = () =>
    page
      .locator('#pause')
      .getAttribute('aria-pressed')
      .then(value => value === 'true');

  await populate(page, game, map);
  // The day's card at midnight, with free build off again: how the day
  // went and what it paid. It stops nothing and takes no focus.
  await size(DESK);
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: false });
  await settle();
  await page.keyboard.press('KeyV');
  await flipFreeBuild(page, game);
  // A card left from a day that paid nothing is put away first.
  if (await page.locator('#day-card').isVisible()) await page.locator('#day-card .close').dispatchEvent('click');
  const beforePay = await budget();
  await page.evaluate(() => document.activeElement?.blur());
  expect(await nextCard()).toBe(true);
  await rewritten();
  const card = await page.locator('#day-card').textContent();
  const earned = Number(/Operating result \+\$([\d,]+)/.exec(card)?.[1].replaceAll(',', ''));
  expect
    .soft(
      /Day \d+ is done/.test(card) && /\d+ of \d+ workers? got in on time|Nobody had a shift/.test(card),
      'the card names the day and the share on time',
    )
    .toBeTruthy();
  expect
    .soft(earned > 0 && (await budget()) === beforePay + earned, 'the budget rises by the money the card names')
    .toBeTruthy();
  expect
    .soft(
      !(await page.evaluate(() => !!document.activeElement?.closest('#day-card'))) && !(await isPaused()),
      'the card takes no focus and does not stop the game',
    )
    .toBeTruthy();

  // Keep the 15-second card up while we check the layouts and take pictures.
  await page.locator('#pause').dispatchEvent('click');
  await shot('pay-5-day-card');
  await page.locator('#stats-button').dispatchEvent('click');
  await settle();
  expect
    .soft((await page.locator('#budget').textContent()).includes(`Operating result +$${earned}.`), 'the numbers keep the last day')
    .toBeTruthy();
  expect
    .soft(
      (await page.locator('#budget').textContent()).includes('a day pays nothing'),
      'the numbers say what free build does, after a day has ended',
    )
    .toBeTruthy();
  // In high contrast the knob of the switch is still drawn.
  await page.emulateMedia({ forcedColors: 'active' });
  const knob = await page.evaluate(() => getComputedStyle(document.querySelector('#free-build'), '::after').backgroundImage);
  await page.emulateMedia({ reducedMotion: null, forcedColors: null });
  expect.soft(knob.includes('gradient'), 'the knob of the switch shows in high contrast').toBeTruthy();
  await shot('pay-6-numbers-after-a-day');
  await page.locator('#stats-button').dispatchEvent('click');
  // On a phone: the budget, the card and the cost all inside the window.
  await size(PHONE);
  await shot('pay-7-phone-day-card');
  const inside = selector =>
    page.locator(selector).evaluate(node => {
      const r = node.getBoundingClientRect();
      return r.width > 0 && r.left >= 0 && r.right <= innerWidth;
    });
  expect
    .soft((await inside('#stats-button')) && (await inside('#day-card')), 'the glance and the card fit a phone')
    .toBeTruthy();
  await page.keyboard.press('KeyR');
  await page.locator('input[name="road-mode"][value="road"]').dispatchEvent('click');
  const mapShows = await page.evaluate(() => {
    const places = [];
    for (let y = 10; y < innerHeight; y += 10)
      for (let x = 10; x < innerWidth; x += 10)
        if (document.elementFromPoint(x, y)?.localName === 'canvas') places.push([x, y]);
    return places;
  });
  const [first] = mapShows;
  if (first) {
    await pointer.click(...first);
    const far = mapShows.filter(([x, y]) => Math.hypot(x - first[0], y - first[1]) >= 20 * camera.zoom).slice(0, 10);
    for (const place of far) {
      await pointer.move(...place);
      if (costShown(await chips()) > 0) break;
    }
  }
  expect
    .soft(costShown(await chips()) > 0 && (await inside('#note')), 'the cost shows on a phone, inside the window')
    .toBeTruthy();
  await shot('pay-8-phone-cost');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
  // On a narrow phone a long line stops short of the close button.
  await size(NARROW);
  const clear = await page.evaluate(() => {
    const line = document.querySelector('#day-card .went');
    line.textContent = '120 of 150 workers got in on time.';
    const range = document.createRange();
    range.selectNodeContents(line);
    const close = document.querySelector('#day-card .close').getBoundingClientRect();
    return [...range.getClientRects()].every(r => r.right <= close.left || r.top >= close.bottom || r.bottom <= close.top);
  });
  await shot('pay-9-narrow-phone-day-card');
  expect.soft(clear, 'on a narrow phone a long line of the card stops short of its close button').toBeTruthy();
  // A press on the card's junction, or on the card, puts the card away,
  // and the keys are the game's again.
  await page.locator('#pause').dispatchEvent('click');
  const junction = await page.locator('#day-card .worst').isVisible();
  await page
    .locator(junction ? '#day-card .worst' : '#day-card')
    .first()
    .click();
  await settle();
  await expect.soft(page.locator('#day-card'), 'a press on the card or on its junction puts it away').toBeHidden();
  await page.keyboard.press('Space');
  const spacePaused = await isPaused();
  expect.soft(spacePaused, 'after the press the space bar pauses the game').toBeTruthy();
  if (spacePaused) await page.keyboard.press('Space');
  await size(DESK);
  // Free build belongs to the town. The hamlet is left with it on, and
  // with the money and the last day it has. The maps below are new
  // towns: each opens with free build off and the starting budget.
  const hamletMoney = await budget();
  await flipFreeBuild(page, game);
  const hamletDay = await page.locator('#budget p').first().textContent();

  // Maps made up from a seed: the same seed gives the same map each time.
  // The last has a park west of the middle of the map.
  for (const seed of [1, 2, 3, 1541347068]) {
    await reloads(() => page.goto(`/?seed=${seed}`));
    await expect.soft(page.locator('#map-link'), `the numbers name map ${seed}`).toHaveText(`Map ${seed}`);
    await expect(page.locator('#clock-day')).toHaveText('Day 1');
    expect
      .soft(
        (await budget()) === STARTING_BUDGET && !(await page.locator('#day-card').isVisible()),
        `map ${seed} is a new town: roads cost money, and it has ${STARTING_BUDGET}`,
      )
      .toBeTruthy();
    await shot(`map-seed-${seed}`);
  }
  /** The clock of the game, in minutes since the start. */
  const minutes = async () => {
    const [, day, hours, mins] = ((await page.locator('#clock').textContent()).match(/Day (\d+)\s*(\d+):(\d+)/) ?? []).map(
      Number,
    );
    return (day - 1) * 1440 + hours * 60 + mins;
  };
  await reloads(() => page.goto('/?play'));
  await expect
    .soft(page.locator('#map-link'), 'maps looked at from links leave the hamlet kept')
    .toHaveText('The first hamlet');
  expect.soft(await minutes(), 'the hamlet that is kept is as old as it was').toBeGreaterThan(600);
  // Its switch is as it was left, and so are its money and its last day.
  // No card shows for a day that ended before the page was opened.
  await expect
    .soft(page.locator('#glance-budget'), 'the kept town opens with free build on, as it was left')
    .toHaveText('Free build');
  expect
    .soft(
      (await page.locator('#budget p').first().textContent()) === hamletDay &&
        !(await page.locator('#day-card').isVisible()),
      'the kept town opens with its last day in the numbers, and with no card for it',
    )
    .toBeTruthy();
  await flipFreeBuild(page, game);
  expect.soft(await budget(), 'the kept town has the money it had').toBe(hamletMoney);
});
