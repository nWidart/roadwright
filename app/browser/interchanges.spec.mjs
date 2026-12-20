import { test, expect } from './fixtures.mjs';
import { PHONE, NARROW } from './browser.mjs';

test('build, extend and undo motorway interchanges', { tag: '@interchanges' }, async ({ page, game, map }) => {
  const { commandOnce, chips, size, shot } = game;
  const { move, click, drag, focus } = map;
  const announce = page.locator('#announce');
  const caption = page.locator('#caption');
  const note = page.locator('#note');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  const build = page.locator('#confirm-placement');
  const rotate = page.locator('#rotate-interchange');
  await click(370, 390);
  await expect(page.locator('#placement-status')).toContainText('Preview only · Unlocks at City Level 5');
  await rotate.selectOption('15');
  await expect(page.locator('#placement-status')).toContainText('15°');
  await expect(build).toBeDisabled();
  await page.keyboard.press('Escape');
  await commandOnce('unlock');
  await commandOnce('free on');
  await focus(370, 390, -380);
  for (const [i, name] of ['Diamond', 'Cloverleaf', 'Partial cloverleaf', 'Trumpet', 'Diverging diamond'].entries()) {
    // The tenth layout takes 0, after 9.
    const digit = String((i + 6) % 10);
    await page.keyboard.press('Digit' + digit);
    await expect(caption).toHaveText(new RegExp('^' + name));
    await move(370, 390);
    await expect.poll(chips).toContain(name);
    await expect(note).not.toHaveAttribute('data-refused');
    await expect.poll(() => note.evaluate(el => Math.abs(el.getBoundingClientRect().left - innerWidth / 2)),
      'keep the label clear of the ramps on desktop').toBeGreaterThan(180);
    await shot('layout-' + digit + '-preview');
    if (name === 'Trumpet') await drag([[370, 390], [470, 450]]);
    else await click(370, 390);
    if (name === 'Diamond') {
      await rotate.selectOption('-5');
      await expect(page.locator('#placement-status')).toContainText('355°');
      await rotate.selectOption('5');
    }
    await build.click();
    await expect(announce).toContainText(name + ' built');
    await page.keyboard.press('KeyV');
    await shot('layout-' + digit + '-built');
    if (name === 'Diamond') {
      // Only the street end takes lights. The motorway end keeps its yield sign.
      await page.keyboard.press('KeyJ');
      await page.keyboard.press('Digit2');
      await move(370, 470);
      await expect.poll(chips, 'the street can have lights').toContain('Put up traffic lights');
      await move(520, 399);
      await expect.poll(chips).toContain('street end');
      await shot('motorway-lights');
      await page.keyboard.press('Digit3');
      await move(500, 399);
      await expect.poll(chips).toContain('Joining traffic yields');
      await click(500, 399);
      await expect(announce).toContainText('Joining traffic yields');
      await shot('motorway-stop');
      await page.keyboard.press('KeyV');
    }
    await page.keyboard.press('Control+KeyZ');
    await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
    await page.keyboard.press('KeyI');
  }
  // Extend a real motorway, then undo just the interchange.
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit8');
  await expect(page.locator('#road-groups label:has(input:checked)')).toHaveAttribute('data-name', 'Highways');
  await expect(page.locator('#highway-direction input:checked')).toHaveValue('2');
  await expect(page.locator('#flip')).toHaveJSProperty('hidden', true);

  await click(65, 390, 'Shift');
  await move(675, 390);
  await expect.poll(chips, 'preview three lanes each way').toContain('3+3');
  await shot('highway-preview');
  await click(675, 390, 'Shift');
  await expect(announce).toContainText('Road built');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  await move(175, 390);
  await expect.poll(chips, 'explain why the crossing is too close to the end').toContain('240 m');
  await move(370, 390);
  await expect.poll(chips, 'snap to the carriageway').toContain('On highway');
  await shot('layout-snapped');
  await click(370, 320);
  await rotate.selectOption('15');
  await click(370, 390);
  await expect(rotate).toBeHidden();
  await expect(page.locator('#placement-status')).toContainText('On highway');
  await click(370, 320);
  await expect(page.locator('#placement-status')).toContainText('15°');
  await click(370, 390);
  await build.click();
  await expect(announce).toContainText('Diamond built');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit5');
  await move(675, 399);
  await expect.poll(chips, 'either end of the pair continues both roads').toContain('Extend both');
  await click(675, 399);
  await move(810, 435);
  await expect.poll(chips, 'extend a three-lane motorway with a two-lane expressway').toContain('2+2');
  await shot('highway-extension');
  await click(810, 435);
  await expect(announce).toContainText('Road built');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+KeyZ');
  await shot('highway-built');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Control+KeyZ');
  await move(370, 390);
  await expect.poll(chips, 'undo leaves the motorway ready to use').toContain('On highway');
  await page.keyboard.press('Digit0');
  await move(370, 390);
  await expect.poll(chips, 'a diverging diamond snaps to the carriageway').toContain('On highway');
  await shot('layout-0-snapped');
  await click(370, 390);
  await build.click();
  await expect(announce).toContainText('Diverging diamond built');
  await page.keyboard.press('KeyV');
  await shot('layout-0-snapped-built');
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('KeyI');
  await move(370, 390);
  await expect.poll(chips, 'undo leaves the motorway ready to use again').toContain('On highway');
  await page.keyboard.press('Control+KeyZ');
  for (const screen of [PHONE, NARROW]) {
    await size(screen);
    await page.keyboard.press('KeyR');
    await page.keyboard.press('Digit6');
    await shot('highways-' + screen.name);
    const choices = page.locator('#road-options label:not([hidden]), #highway-direction label');
    await expect(page.locator('#tools [data-tool=road]')).toBeInViewport({ ratio: 1 });
    await expect(page.locator('#tools [data-tool=layout]')).toBeInViewport({ ratio: 1 });
    await expect.poll(() => choices.evaluateAll(labels => labels.every(label => {
      const r = label.getBoundingClientRect();
      return r.width > 0 && r.left >= 0 && r.right <= innerWidth;
    })), 'highway choices fit on ' + screen.name).toBe(true);
    await page.keyboard.press('KeyI');
    await page.keyboard.press('Digit9');
    await shot('layout-' + screen.name);
    const layouts = page.locator('#layout-items label');
    await expect.poll(() => layouts.evaluateAll(labels => {
      const tiles = labels.map(label => label.getBoundingClientRect());
      return tiles.every(r => r.left >= 0 && r.right <= innerWidth) &&
        tiles[4].top === tiles[0].top && tiles[5].top > tiles[4].top && tiles[9].top === tiles[5].top;
    }), 'all layouts fit in two rows on ' + screen.name).toBe(true);
  }
});

test('standalone diamond shows obstructions through rotation', { tag: '@interchanges' }, async ({ page, game, map }) => {
  await game.commandOnce('unlock');
  await game.commandOnce('free on');
  await map.focus(300, 390, -380);
  const status = page.locator('#placement-status');
  const build = page.locator('#confirm-placement');
  const rotate = page.locator('#rotate-interchange');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  await map.click(30, 390);
  await expect(status).toContainText('water');
  await expect(build).toBeDisabled();
  await page.getByRole('combobox', { name: 'Rotate interchange' }).selectOption('-5');
  await expect(status).toContainText('355°');
  await game.shot('diamond-water-turned');
  await map.click(370, 390);
  await expect(build).toBeEnabled();
  await expect(status).toContainText('355°');
  await game.shot('diamond-dry');
  await map.drag([[370, 390], [470, 450]]);
  await map.click(350, 390);
  await expect(status).toContainText('30°');
  await page.keyboard.press('Digit7');
  await expect(status).toBeHidden();
  await page.keyboard.press('Digit6');
  await map.click(30, 390);
  await expect(status).toContainText('0°');
  await game.shot('diamond-water');
  await rotate.selectOption('15');
  await page.locator('#cancel-placement').click();
  await map.click(370, 390);
  await expect(status).toContainText('0°');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit4');
  await map.click(585, 350, 'Shift');
  await map.click(585, 430, 'Shift');
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit6');
  await map.click(370, 390);
  await expect(status).toContainText('2 m');
  await expect(build).toBeDisabled();
  await game.shot('diamond-road');
  await rotate.selectOption('90');
  await expect(build).toBeEnabled();
  await expect(status).toContainText('90°');
  await game.shot('diamond-clear');
  // Frame the staged site by hand before narrowing the viewport.
  await map.zoomAt(370, 390, 240);
  await map.rightDrag(map.at(370, 390), { x: 160, y: 270 });
  await game.size(NARROW);
  for (const control of [build, rotate, page.locator('#cancel-placement'), page.locator('#placement canvas')]) {
    await expect(control).toBeInViewport({ ratio: 1 });
  }
  await game.shot('diamond-narrow');
  await build.click();
  await expect(page.locator('#announce')).toContainText('Diamond built');
  await page.keyboard.press('Control+KeyZ');
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'false');
});

test('paired motorway previews a ramp and level 2 overpass before building', { tag: '@interchanges' }, async ({ page, game, map }) => {
  await game.commandOnce('unlock');
  await game.commandOnce('free on');
  await map.focus(370, 390, -380);
  for (const key of ['r', 'r', 'r', '8']) await page.keyboard.press(key);
  await map.click(465, 225, 'Shift');
  await map.click(465, 495, 'Shift');
  await expect(page.locator('#announce')).toContainText('Road built');
  await page.keyboard.press('Escape');
  await map.click(55, 390, 'Shift');
  await map.move(335, 390);
  await expect.poll(game.chips).toContain('3+3');
  await game.shot('motorway-ground');
  await page.keyboard.press('3');
  await expect.poll(game.chips).toContain('Ground → level 2');
  await game.shot('motorway-ramp');
  await map.click(335, 390, 'Shift');
  await map.move(615, 390);
  await expect.poll(game.chips).toContain('Overpass');
  await expect(page.locator('#note')).toHaveAttribute('data-level', '2');
  await expect(page.locator('#note')).not.toHaveAttribute('data-refused');
  await map.focus(465, 390, -720);
  await map.move(615, 390);
  await page.keyboard.press('2');
  await expect.poll(game.chips).toContain('Level 2 → level 1');
  await game.shot('motorway-descent');
  await page.keyboard.press('3');
  await expect.poll(game.chips).toContain('Overpass');
  const label = await page.locator('#note').boundingBox();
  const crossing = map.at(465, 390);
  const tip = map.at(615, 390);
  expect(label.x + label.width).toBeGreaterThan(tip.x - 60);
  const halfWidth = 16 * map.camera.zoom;
  expect(label.y + label.height < crossing.y - halfWidth || label.y > crossing.y + halfWidth).toBe(true);
  await game.shot('motorway-overpass-preview');
  await map.click(615, 390, 'Shift');
  await expect(page.locator('#announce')).toContainText('Road built');
  await page.keyboard.press('v');
  await game.shot('motorway-overpass-built');
});
