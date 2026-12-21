import { freeHamlet } from './hamlet.mjs';
import { roadGroup } from './town.mjs';
import { test, expect } from './fixtures.mjs';

test('draw a bend and recover a refused exit before confirming', { tag: ['@interchanges', '@guided'] }, async ({ page, game, map }) => {
  const { click, drag, focus, hold, move } = map;
  const { commandOnce } = game;
  // Give the tool highlight time to move to the active button.
  const shot = name => game.shot(name, 250);
  const note = page.locator('#note');
  const status = page.locator('#placement-status');
  const build = page.locator('#confirm-placement');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  await click(370, 390);
  await page.locator('#rotate-interchange').selectOption('15');
  await expect(build).toBeDisabled();
  await shot('locked');
  await page.locator('#cancel-placement').click();
  await commandOnce('unlock');
  await commandOnce('free on');
  await focus(370, 390, -380);
  await page.keyboard.press('KeyR');
  await hold([[180, 370], [300, 315], [420, 370]]);
  await expect(note).toContainText('Bend');
  await shot('bow');
  await page.mouse.up();
  await expect(page.locator('#announce')).toContainText('Road built');
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit8');
  await click(65, 390, 'Shift');
  await click(675, 390, 'Shift');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  await click(370, 390);
  await expect(status).toContainText('Through lanes connected');
  await shot('through');
  await page.locator('#cancel-placement').click();
  await page.keyboard.press('KeyR');
  await page.locator('input[name="road-group"][value="2"]').locator('..').click();
  await expect(page.getByRole('button', { name: 'Exit', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Add exit' }).click();
  await click(300, 404);
  await expect(status).toContainText('Deceleration');
  await shot('exit');
  await click(420, 340);
  await expect(status).toContainText('right');
  await expect(build).toBeDisabled();
  await shot('wrong-side');
  await drag([[420, 340], [420, 460]]);
  await expect(build).toBeEnabled();
  await shot('corrected');
  await build.click();
  await expect(page.locator('#announce')).toContainText('Exit built');
  await page.keyboard.press('KeyV');
  await move(400, 490);
  await shot('exit-built');
  await page.keyboard.press('Control+KeyZ');
  await click(450, 399);
  const panel = page.locator('#road-properties');
  await expect(panel.getByText('Exit', { exact: true })).toBeVisible();
  await shot('inspect');
  await panel.getByText('Entrance', { exact: true }).click();
  await expect(status).toContainText('Acceleration');
  await shot('entrance');
  await build.click();
  await expect(page.locator('#announce')).toContainText('Entrance built');
  await page.keyboard.press('Control+z');
  await page.keyboard.press('KeyV');
  await click(450, 399);
  const exit = panel.getByText('Exit', { exact: true });
  await expect(exit).toBeVisible();
  await page.keyboard.press('Control+z');
  // Simulate a queued activation of a button whose selection is now stale.
  await exit.dispatchEvent('click');
  await expect(page.locator('#announce')).toContainText('Select the road again');
  await expect(page.locator('#placement')).toBeHidden();
});

test('a hold moves the start, a rejected drag keeps it', { tag: '@interchanges' }, async ({ page, game, map }) => {
  await game.commandOnce('unlock');
  await game.commandOnce('free on');
  await map.focus(370, 390, -380);
  await page.keyboard.press('KeyR');
  await map.move(180, 390);
  await page.mouse.down();
  await page.waitForTimeout(220);
  await map.move(300, 390);
  await page.mouse.up();
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
  await map.move(420, 390);
  await expect(page.locator('#note')).toContainText('120 m');
  await map.click(420, 390);
  await page.keyboard.press('Escape');
  await map.click(300, 340);
  await map.move(420, 340);
  await expect(page.locator('#note')).toContainText(/Parallel · (49|50|51) m apart/);
  await page.keyboard.press('Escape');
  await map.click(360, 300);
  await map.move(360, 470);
  await expect(page.locator('#note')).toContainText('Junction');
  await page.keyboard.press('Escape');
  await page.keyboard.press('PageUp');
  await map.click(360, 300);
  await map.move(360, 470);
  await expect(page.locator('#note')).toContainText('Overpass');
  await page.keyboard.press('Escape');
  await page.keyboard.press('PageDown');
  await page.keyboard.press('Control+KeyZ');

  // A street cannot cross a motorway at grade. Moving the endpoint
  // sideways should still draw from the original point.
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit8');
  await map.click(65, 390, 'Shift');
  await map.click(675, 390, 'Shift');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyR');
  await map.drag([[300, 290], [300, 490]]);
  await expect(page.locator('#note')).toHaveAttribute('data-refused');
  await expect(page.locator('#announce')).toContainText('motorway');
  await map.move(400, 290);
  await expect(page.locator('#note')).toContainText(/(99|100|101) m/);
  await map.click(400, 290);
  await expect(page.locator('#announce')).toContainText('Road built');
});

test.describe('finger drawing', () => {
  test.use({ hasTouch: true });
  test('draw with one finger and start a new street after a smooth tap', { tag: '@interchanges' }, async ({ page, game, map }) => {
    // Match the touch camera before commands or tools change the fitted area.
    const top = await page.locator('#top .card:not(#bus-panel, #camera-controls, #touch-zoom)').evaluateAll(cards => cards
      .map(card => card.getBoundingClientRect())
      .filter(box => box.width > 0 && box.left <= innerWidth / 2 && box.right >= innerWidth / 2)
      .reduce((top, box) => Math.max(top, box.bottom), 70));
    const bottom = await page.locator('#dock').evaluate(dock => dock.getBoundingClientRect().top - 8);
    const room = Math.max(120, bottom - top);
    map.camera.zoom = Math.min(map.width, room) / (2 * map.TILE.size * 0.42 + 200);
    map.camera.x = map.width / 2 - map.camera.zoom * map.TILE.x;
    map.camera.y = top + room / 2 - map.camera.zoom * map.TILE.y;
    await game.commandOnce('unlock');
    await game.commandOnce('free on');
    await map.focus(370, 390, -380);
    await page.keyboard.press('KeyR');
    const tap = async (x, y) => {
      const point = map.at(x, y);
      await page.touchscreen.tap(point.x, point.y);
    };
    await map.touch('touchStart', [[180, 390]]);
    await map.touch('touchMove', [[300, 390]]);
    await map.touch('touchEnd', []);
    await expect(page.locator('#announce')).toContainText('Road built');
    await tap(300, 390);
    await expect(page.locator('input[name=road-curve][value="1"]')).toBeChecked();
    await map.touch('touchStart', [[420, 460]]);
    await expect(page.locator('#note')).toContainText('Radius');
    await game.shot('smooth-turn', 250);
    await map.touch('touchCancel', []);
    await page.locator('#smooth-taps').tap();
    await map.touch('touchStart', [[420, 460]]);
    await expect(page.locator('#note')).not.toContainText('Radius');
    await map.touch('touchCancel', []);
    await page.locator('#smooth-taps').tap();
    await expect(page.locator('#smooth-taps')).toHaveAttribute('aria-pressed', 'true');
    await map.touch('touchStart', [[420, 460]]);
    await expect(page.locator('#note')).toContainText('Radius');
    await map.touch('touchEnd', []);
    await expect(page.locator('#announce')).toContainText('Road built');
    await expect(page.locator('#step-back')).toHaveText('New street');
    await expect(page.locator('#continuation')).toBeVisible();
    await game.shot('continue', 250);
    await page.locator('#step-back').tap();
    await expect(page.locator('#step-back')).toHaveText('Back');
    await tap(180, 465);
    await map.touch('touchStart', [[300, 465]]);
    await expect(page.locator('#continuation')).toBeHidden();
    await expect(page.locator('#note')).toContainText(/Parallel.*(119|120|121) m/);
    await game.shot('independent', 250);
    await map.touch('touchCancel', []);
    await page.keyboard.press('Escape');
    await page.keyboard.press('KeyI');
    await page.keyboard.press('Digit6');
    await tap(355, 390);
    await expect(page.locator('#confirm-placement')).toBeDisabled();
    await page.locator('#cancel-placement').tap();
    await expect(page.locator('#placement')).toBeHidden();
  });
});

test.describe('Inspect a highway by touch', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });

  test('only live highway edges offer ramps, cancellation leaves the road intact', { tag: '@interchanges' }, async ({ page, game, map }) => {
    const { zoomTo, road } = await freeHamlet(page, game, map);
    const { x, y } = map.TILE;
    await zoomTo(x, y, 0.52);
    const inspect = async () => {
      await page.keyboard.press('KeyV');
      await map.touch('touchStart', [[x, y + 9]]);
      await map.touch('touchEnd', []);
      await expect(page.locator('#road-properties')).toBeVisible();
    };
    const exit = page.locator('#road-properties button').filter({ hasText: /^Exit$/ });
    await roadGroup(page, 'Two-way');
    await road([[x - 250, y], [x + 250, y]]);
    await inspect();
    await expect(exit).toBeHidden();
    await page.keyboard.press('Control+z');
    await roadGroup(page, 'Highways');
    await page.keyboard.press('Digit8');
    await road([[x - 250, y], [x + 250, y]]);
    await inspect();
    await exit.tap();
    await expect(page.locator('#placement-status')).toContainText('Deceleration');
    await expect(page.locator('#confirm-placement')).toBeEnabled();
    await game.shot('phone-exit', 250);
    await page.locator('#cancel-placement').tap();
    await expect(page.locator('#placement')).toBeHidden();
    // The inspector made room on this small screen by moving the map.
    // Undo must remove the highway itself, with no pending ramp in history.
    await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'false');
    await page.keyboard.press('Control+z');
    await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
  });
});

test('connect both ramp directions to a raised street', { tag: ['@interchanges', '@ramp-deck'] }, async ({ page, game, map }) => {
  await game.commandOnce('unlock');
  await game.commandOnce('free on');
  await map.focus(370, 390, -380);
  await roadGroup(page, 'Two-way');
  await page.keyboard.press('PageUp');
  await map.click(420, 425, 'Shift');
  await map.click(420, 540, 'Shift');
  await page.keyboard.press('Escape');
  await roadGroup(page, 'Highways');
  await page.keyboard.press('PageDown');
  await page.keyboard.press('Digit8');
  await map.click(65, 390, 'Shift');
  await map.click(675, 390, 'Shift');
  const status = page.locator('#placement-status');
  await map.focus(420, 435, -500);
  for (const [mode, pin] of [['exit', 270], ['entrance', 570]]) {
    await page.getByRole('button', { name: 'Add ' + mode }).click();
    await map.click(pin, 404);
    await expect(status).toContainText('Open end');
    await game.shot(mode + '-open', 250);
    await map.click(422, 475);
    await expect(status).toContainText('Connected');
    await expect(status).toContainText('Level 1');
    await game.shot(mode + '-deck', 250);
    await page.locator('#confirm-placement').click();
    await expect(page.locator('#announce')).toContainText('built');
    await page.keyboard.press('KeyV');
    await map.move(415, 540);
    await game.shot(mode + '-joined', 250);
    await page.keyboard.press('Control+z');
    await roadGroup(page, 'Highways');
  }
});

test('repair a highway lane and undo a ramp removal', { tag: ['@interchanges', '@lane-repair'] }, async ({ page, game, map }) => {
  const { zoomTo, road } = await freeHamlet(page, game, map);
  const { x, y } = map.TILE;
  await zoomTo(x, y, 1.25);
  await roadGroup(page, 'Highways');
  await page.keyboard.press('Digit8');
  await road([[x - 250, y], [x + 250, y]]);
  await page.keyboard.press('KeyV');
  const panel = page.locator('#road-properties');
  const preview = page.locator('#edit-preview');
  const action = name => panel.getByRole('button', { name, exact: true }).click();
  const apply = () => preview.getByText('Apply', { exact: true }).click();
  await map.click(x, y + 9);
  await expect(panel).toContainText('Forward 3');
  await game.shot('highway-actions', 250);
  await action('Remove lane');
  await expect(preview).toContainText('highlighted lane');
  await game.shot('highway-narrow', 250);
  await apply();
  await map.click(x, y + 9);
  await expect(panel).toContainText('Forward 2');
  await game.shot('highway-repaired', 250);
  await page.keyboard.press('Control+z');
  await map.click(x, y + 9);
  await action('Exit');
  await map.click(x + 120, y + 75);
  await page.locator('#confirm-placement').click();
  await page.keyboard.press('KeyV');
  await map.click(x - 45, y + 9);
  await expect(panel).toContainText('Forward 4');
  await game.shot('with-exit', 250);
  await map.click(x + 117, y + 73);
  await expect(panel).toContainText('Forward 1');
  await action('Remove road');
  await expect(preview).toContainText('auxiliary lane');
  await game.shot('remove-exit', 250);
  await apply();
  await map.click(x - 45, y + 9);
  await expect(panel).toContainText('Forward 3');
  await game.shot('exit-cleaned', 250);
  await page.keyboard.press('Control+z');
  await map.click(x - 45, y + 9);
  await expect(panel).toContainText('Forward 4');
  await game.shot('exit-restored', 250);
});
