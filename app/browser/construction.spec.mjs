import { test, expect } from './fixtures.mjs';
import { PHONE } from './browser.mjs';
import { STARTING_BUDGET, costShown, panels, flipFreeBuild, pickBuilding, buildLanes, lane, homes } from './town.mjs';

test.describe.configure({ timeout: 120_000 });

test('Starting budget, building deck and locked roads', { tag: '@town' }, async ({ page, game }) => {
  const { shot } = game;

  // A new game: the starting tile of the hamlet with no roads on it, money
  // to build with, and the cards of Level 1 to put up.
  await shot('town-0');
  await expect(page.locator('#glance-budget')).toHaveText('$6,000');
  await expect.soft(page.locator('#deck-tray'), 'the deck waits for Build').toBeHidden();
  await page.keyboard.press('KeyB');
  await expect(page.locator('.deck-card:visible').first()).toBeVisible();
  // The Build tool puts up the card picked: B goes on to the next card.
  const caption = page.locator('#caption');
  await expect(caption).not.toBeEmpty();
  const firstCard = await caption.textContent();
  await page.keyboard.press('KeyB');
  await expect(caption).not.toHaveText(firstCard);
  await expect(caption).not.toBeEmpty();
  await page.keyboard.press('KeyV');
  // Roads and levels that wait for a bigger town say when they unlock.
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit3');
  const announcement = page.locator('#announce');
  await expect(announcement).toContainText(/Unlocks at City Level \d/);
  await page.keyboard.press('PageUp');
  await expect(announcement).toContainText(/Unlocks at City Level \d/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
});

test('Construction costs, refused roads and refunds', { tag: '@town' }, async ({ page, game, map }) => {
  const { cdp, settle, shot, chips, budget, commandOnce } = game;
  const { click, move, touch, grid } = map;

  await buildLanes(page, game, map);
  await shot('town-lanes');
  await flipFreeBuild(page, game);
  await commandOnce(`budget ${300 - STARTING_BUDGET}`);
  const crew = await budget();
  expect.soft(crew, 'the console takes money away').toBe(300);
  await page.keyboard.press('KeyR');
  await click(330, 570);
  await move(420, 570);
  const affordable = await chips();
  const cost = costShown(affordable);
  expect.soft(cost, 'a road being drawn shows what it costs').toBeGreaterThan(0);
  await shot('pay-1-cost');
  // A road the town cannot pay for: shown as one that cannot be built, with
  // why. A click builds nothing and leaves the road being drawn.
  await move(650, 575);
  const short = await chips();
  expect
    .soft(
      short.startsWith('REFUSED') && short.includes(`You have $${crew} left`),
      'a road that costs too much is refused, with why',
    )
    .toBeTruthy();
  await shot('pay-2-short');
  // The switch flipped from the keyboard, with the pointer left where it
  // is: the preview is shown again for the budget as it is now.
  await page.locator('#free-build').dispatchEvent('click');
  await settle();
  const freed = await chips();
  await page.locator('#free-build').dispatchEvent('click');
  await settle();
  expect
    .soft(
      !freed.startsWith('REFUSED') && !/\$/.test(freed) && (await chips()) === short,
      'the preview follows the switch while the pointer is still',
    )
    .toBeTruthy();
  await click(650, 575);
  await move(420, 570);
  expect
    .soft(
      (await page.locator('#announce').textContent()).startsWith('Costs') &&
        (await chips()) === affordable &&
        (await budget()) === crew,
      'a refused click builds nothing and leaves the road being drawn',
    )
    .toBeTruthy();
  await click(420, 570);
  await page.keyboard.press('Escape');
  expect.soft(await budget(), 'a road built takes the cost shown from the budget').toBe(crew - cost);
  // The other tools that make roads, and the one that takes them away.
  await page.keyboard.press('KeyP');
  await move(375, 585);
  expect.soft(costShown(await chips()), 'a parallel road shows what it costs').toBeGreaterThan(0);
  await page.keyboard.press('KeyG');
  await grid([430, 380], [560, 380], [560, 520], false);
  expect.soft(await chips(), 'a grid shows what it costs, or that it costs too much').toMatch(/\$/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyG');
  await page.keyboard.press('KeyI');
  await move(275, 470);
  expect.soft(await chips(), 'a roundabout shows what it costs, or that it costs too much').toMatch(/\$/);
  await page.keyboard.press('KeyX');
  await move(375, 570);
  expect.soft(await chips(), 'the bulldozer shows what a road gives back').toMatch(/\[\+\$\d+\]/);
  await page.keyboard.press('KeyV');
  await page.keyboard.press('Control+KeyZ');
  expect.soft(await budget(), 'undo gives the money back').toBe(crew);
  // A finger taps with no move before it: the note read out is the one
  // for where it tapped, not for where the pointer was last.
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  const fingerTap = async (x, y) => {
    await touch('touchStart', [[x, y]]);
    await touch('touchEnd', []);
  };
  await page.keyboard.press('KeyR');
  await fingerTap(330, 570);
  await fingerTap(650, 575);
  const tapShort = await page.locator('#announce').textContent();
  expect
    .soft(
      tapShort.startsWith('Costs $') && tapShort.includes(`You have $${crew} left`),
      'a tap on a road end that costs too much says so',
    )
    .toBeTruthy();
  await page.keyboard.press('Escape');
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: false });
  await page.keyboard.press('KeyV');
  await page.locator('#stats-button').dispatchEvent('click');
  await settle();
  expect
    .soft(
      (await page.locator('#budget').textContent()).includes('a day pays nothing'),
      'the numbers say what free build does, before a day has ended',
    )
    .toBeTruthy();
  await shot('pay-3-numbers');
  await page.locator('#stats-button').dispatchEvent('click');
  // Free build hides the budget and road costs.
  await flipFreeBuild(page, game);
  await expect.soft(page.locator('#glance-budget'), 'with free build on the glance says so').toHaveText('Free build');
  await page.keyboard.press('KeyR');
  await click(330, 570);
  await move(650, 575);
  expect
    .soft(!(await chips()).startsWith('REFUSED') && !/\$/.test(await chips()), 'with free build on a road shows no cost')
    .toBeTruthy();
  await shot('pay-4-free-build');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
});

test('Building previews, rows of homes and resident details', { tag: '@town' }, async ({ page, game, map }) => {
  const { settle, shot, chips, size } = game;
  const { click, move, drag, focus, grid } = map;

  await buildLanes(page, game, map);
  // Closer in on the hamlet.
  await focus(215, 470, -250);
  await shot('town-1');

  // The Build tool: the kinds of building along its strip, and the models
  // of the kind picked.
  await pickBuilding(page, game, 0);
  await page.locator('#build-models label:has(input[value="1"])').first().hover();
  await expect(page.locator('#tip')).toBeVisible();
  await expect(page.locator('#tip')).toContainText('Medium residential');
  await page.locator('#build-models label:has(input[value="2"])').first().hover();
  await shot('strip-build-tip');
  await page.locator('#build-kinds label:has(input[value="2"])').first().hover();
  await shot('strip-build-tabs-tip');
  await move(345, 520);
  await expect(page.locator('#tip')).toBeHidden();
  await move(345, 520);
  expect.soft((await chips()).startsWith('[Small residential]'), 'a home beside a road shows what it is').toBeTruthy();
  await shot('home-preview');
  await move(300, 395);
  expect
    .soft(
      (await chips()).startsWith('REFUSED') && (await chips()).includes('beside a road'),
      'a building away from the roads is refused, with why',
    )
    .toBeTruthy();
  await pickBuilding(page, game, 2);
  await move(268, 565);
  await shot('town-2');
  await click(268, 565);
  await expect.soft(page.locator('#announce'), 'a click puts up the building').toHaveText('Small office built');
  await move(268, 565);
  expect.soft((await chips()).startsWith('REFUSED'), 'a building cannot go up where one stands').toBeTruthy();
  await shot('office-preview-occupied');
  await pickBuilding(page, game, 1);
  await move(120, 450);
  await shot('town-3');
  await pickBuilding(page, game, 0, 2);

  // A row of homes up the east side of the north lane.
  await drag(homes);
  await move(60, 420);
  await shot('town-4');
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('Control+KeyY');

  // A grid laid over the row: the preview shows the buildings in its way,
  // and undo puts them back.
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyG');
  await grid([250, 440], [250, 360], [180, 360], false);
  const gridHomes = await chips();
  expect.soft(gridHomes, 'a grid laid over homes shows the buildings in its way').toMatch(/\[\d+ buildings? removed\]/);
  await shot('room-1-grid-over-homes-preview');
  await click(180, 360);
  await move(60, 420);
  await shot('room-2-grid-over-homes-after');
  await page.keyboard.press('Control+KeyZ');
  await shot('room-3-grid-over-homes-undone');
  await page.keyboard.press('KeyG');
  await page.keyboard.press('KeyX');
  await move(285, 558);
  await shot('town-5');
  await click(285, 558);
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('KeyV');
  await click(285, 558);

  // A home of the row: its panel, with what it needs and who lives there.
  await click(...lane(0.5));
  expect
    .soft(
      (await page.locator('#building-name').textContent()).startsWith('Medium residential') &&
        (await panels(page)) === '#building-panel',
      'a click on a home shows its panel',
    )
    .toBeTruthy();
  await shot('card-1-building');
  await page.locator('.bp-tab:nth-child(2)').first().click();
  await settle();
  const residents = page.locator('#bp-people .bp-open');
  const rows = await residents.count();
  if (!rows) {
    await expect(page.locator('#bp-people .bp-empty')).toHaveText('Nobody lives here yet.');
    await expect(page.locator('#bp-people .bp-people')).toBeHidden();
  }
  await shot('card-2-building-residents');
  if (rows > 0) {
    // A resident opens in the inspector, which goes back to the home.
    const name = await page.evaluate(() => document.querySelector('#bp-people .bp-name').firstChild.textContent);
    await residents.first().click();
    await settle();
    expect(await panels(page)).toBe('#inspector');
    await expect(page.locator('#inspector-name')).toContainText(name);
    await expect(page.locator('#inspector-back')).toContainText('Medium residential');
    await shot('card-3-resident');
    await page.keyboard.press('Escape');
    expect(await panels(page)).toBe('#building-panel');
    await expect(page.locator('.bp-tab[aria-selected="true"]')).toHaveText(/^Residents/);
  }
  // The same panel on a phone: it fits, on either tab.
  await size(PHONE);
  const panelFits = () =>
    page.locator('#building-panel').evaluate(e => {
      const r = e.getBoundingClientRect();
      return !e.hidden && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && e.scrollWidth <= e.clientWidth;
    });
  for (const tab of [1, 2]) {
    await page.locator(`.bp-tab:nth-child(${tab})`).click();
    await settle();
    const fits = await panelFits();
    expect.soft(fits, `a building panel fits a phone, on tab ${tab}`).toBeTruthy();
    await shot(`card-${3 + tab}-phone-building`);
  }
});

test('a factory explains its missing input in the building panel', { tag: '@town' }, async ({ game, page, map }) => {
  await buildLanes(page, game, map);
  await page.locator('#pause').click();
  await pickBuilding(page, game, 3, 5);
  await map.click(210, 452);
  await expect(page.locator('#announce')).toHaveText('Food factory built');
  await page.keyboard.press('KeyV');
  await map.click(210, 452);
  await expect(page.locator('#building-name')).toHaveText('Food factory');
  await expect(page.locator('.bp-stock')).toContainText('0 of 2 loads. Waiting for grain or fish.');
  await game.shot('factory-stock');
});

test('Building previews show pollution and projected satisfaction before placing a home', { tag: '@town' }, async ({ page, game, map }) => {
  await buildLanes(page, game, map);
  await map.focus(230, 470, -600);
  await pickBuilding(page, game, 3, 7);
  await map.click(210, 510);
  await expect(page.locator('#announce')).toHaveText('Steel mill built');
  await pickBuilding(page, game, 0);
  await map.move(210, 460);
  const note = page.locator('#note');
  await expect(note).toContainText(/Est. satisfaction \d+%/);
  await expect(note).toContainText(/Air pollution −\d+/);
  await expect(note).toContainText(/Noise −30/);
  await game.shot('home-near-mill');
  await map.move(210, 510);
  await expect(note).toHaveAttribute('data-refused', '');
  await expect(note).not.toContainText('satisfaction');
  await map.move(33, 542);
  await expect(note).toContainText('Est. satisfaction 100%');
  await expect(note).not.toContainText('Air pollution');
  await game.shot('home-away-from-mill');

  await map.rightDrag(map.at(210, 460), { x: 190, y: 370 });
  await game.size(PHONE);
  await game.cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  await map.touch('touchStart', [[210, 460]]);
  await expect(note).toBeVisible();
  await expect(note).toContainText('Noise −30');
  const box = await note.boundingBox();
  expect(box.y + box.height).toBeLessThan(map.at(210, 460).y - 30);
  await game.shot('home-near-mill-phone');
  await map.touch('touchEnd', []);
});
