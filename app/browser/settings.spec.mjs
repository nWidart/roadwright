import { test, expect } from './fixtures.mjs';

test('settings fit the desktop and shortcuts can be reassigned and reset', { tag: '@settings' }, async ({ page, game }) => {
  test.setTimeout(60_000);
  const settings = page.locator('#settings');
  const open = page.locator('#settings-button');
  const pin = page.locator('#pin-help');
  const mute = page.locator('#settings-mute');
  const scale = page.locator('#ui-scale');
  const bind = action => page.locator(`[data-bind="${action}"]`);
  const road = bind('road');
  const status = page.locator('#key-status');
  const tool = page.locator('canvas[data-tool]');
  const key = code => page.keyboard.press(code);
  const roadButton = page.locator('button[data-tool=road]');
  const expectRoadLabels = async () => {
    const group = page.locator('label:has(input[name=road-group])').first();
    await expect(roadButton).toHaveAttribute('aria-keyshortcuts', 'Q');
    await expect(roadButton).toHaveAttribute('data-key', 'Q');
    await expect(group.locator('input')).toHaveAttribute('aria-keyshortcuts', 'Q');
    await expect(group).toHaveAttribute('data-key', 'Q');
    await expect(roadButton.locator('kbd')).toHaveText('Q');
  };

  await page.locator('#overlay-button').click();
  await open.click();
  await expect(settings).toBeVisible();
  await pin.check();
  await mute.check();
  await scale.selectOption('1.1');
  await scale.press('KeyR');
  await expect(tool).toHaveAttribute('data-tool', 'look');

  await page.locator('#keys-tab').click();
  for (const width of [821, 1024, 1280, 1440]) {
    await test.step(`Check desktop controls at ${width}px`, async () => {
      await page.setViewportSize({ width, height: width === 1024 ? 768 : 850 });
      await game.settle();
      const clock = await page.locator('#time').boundingBox();
      const right = clock.x + clock.width;
      expect((await page.locator('#overlays').boundingBox()).x).toBeGreaterThan(right);
      for (const id of ['towns', 'settings-button', 'reference-button', 'overlay-button']) {
        const box = await page.locator('#' + id).boundingBox();
        expect(box.width, id).toBeGreaterThan(0);
        expect(box.x, id).toBeGreaterThan(right);
        expect(box.x + box.width, id).toBeLessThanOrEqual(width);
      }
      const overflow = await page.locator('#settings, #settings *').evaluateAll(nodes =>
        nodes.filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.id || e.tagName));
      expect(overflow).toEqual([]);
      for (const panel of [settings, page.locator('#key-groups')]) {
        expect(await panel.evaluate(e => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1);
      }
      await game.shot('settings-' + width);
    });
  }

  await road.click();
  await key('Digit1');
  await expect(status).toHaveAttribute('data-error');
  await key('KeyB');
  await expect(status).toContainText('Build');
  await game.shot('conflict');
  await key('Escape');
  await expect(settings).toBeVisible();
  await expect(road.locator('kbd')).toHaveText('R');
  await expect(bind('build').locator('kbd')).toHaveText('B');
  await key('Enter');
  await expect(road).toBeFocused();
  await expect(road).toHaveAttribute('aria-pressed', 'true');
  await key('Tab');
  await expect(bind('build')).toBeFocused();
  await expect(page.locator('#key-groups [aria-pressed=true]')).toHaveCount(0);
  await bind('turnLeft').click();
  await key('KeyR');
  await expect(status).toContainText('Road');
  await key('F4');
  await road.click();
  await key('KeyQ');
  await bind('reshape').click();
  await key('KeyR');
  await bind('addlane').click();
  await key('F3');
  await bind('watch').click();
  await key('KeyZ');
  await key('Escape');
  await expect(settings).toBeHidden();
  await expect(open).toBeFocused();
  await expectRoadLabels();
  await expect(page.locator('#help')).toContainText('Q to draw');
  await game.reloads(() => page.reload());
  await expectRoadLabels();
  await page.locator('#reference-button').click();
  const watch = page.locator('#reference-results li').filter({ has: page.getByText('Watch traffic', { exact: true }) });
  await expect(watch.locator('kbd')).toHaveText('Z');
  await page.locator('#reference-close').click();
  await expect(scale).toHaveValue('1.1');
  await expect(pin).toBeChecked();
  await expect(mute).toBeChecked();
  await expect(page.locator('#mute')).toHaveAttribute('aria-pressed', 'true');

  const editor = await page.evaluateHandle(() => document.body.appendChild(document.createElement('textarea')));
  await editor.press('KeyQ');
  await expect(tool).toHaveAttribute('data-tool', 'look');
  await editor.evaluate(e => e.remove());
  await key('KeyK');
  await expect(tool).toHaveAttribute('data-tool', 'look');
  await key('KeyQ');
  await expect(tool).toHaveAttribute('data-tool', 'road');
  await expect(page.locator('#help')).toContainText('Q again');
  await game.shot('remapped');
  await key('KeyR');
  const reshape = page.locator('input[value=reshape]');
  await expect(reshape).toBeChecked();
  await expect(reshape).toHaveAttribute('aria-keyshortcuts', 'R');
  const body = page.locator('body');
  await key('Control+KeyZ');
  await expect(body).not.toHaveAttribute('data-watch');
  await key('KeyZ');
  await expect(body).toHaveAttribute('data-watch');
  await key('KeyZ');
  await expect(body).not.toHaveAttribute('data-watch');
  await key('KeyT');
  await expect(page.locator('#tiles-button')).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#pause').click();
  await key('KeyM');
  await open.click();
  await expect(mute).not.toBeChecked();
  await page.locator('#keys-tab').click();
  await page.locator('#reset-keys').click();
  await expect(pin).toBeChecked();
  await expect(scale).toHaveValue('1.1');
  await page.locator('#settings-close').click();
  await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'true');
  await game.reloads(() => page.reload());
  await key('KeyR');
  await expect(tool).toHaveAttribute('data-tool', 'road');
  await expect(roadButton.locator('kbd')).toHaveText('R');
});

test('speed changes and cancelling a road play one cue each', { tag: '@settings' }, async ({ page, game }) => {
  // Count just tool sounds, even if a slow test reaches the first piece.
  await game.reloads(async () => {
    await page.evaluate(() => localStorage.setItem('roadwright.audio', JSON.stringify({ music: 0, environment: 0 })));
    await page.reload();
  });
  await page.keyboard.press('KeyR');
  // The game decodes the sound samples after page load.
  await page.waitForTimeout(400);
  const pause = page.locator('#pause');
  if (await pause.getAttribute('aria-pressed') !== 'true') await pause.click();
  await expect(pause).toHaveAttribute('aria-pressed', 'true');
  await page.waitForTimeout(100);
  // Chrome stays muted. Compare the buffers the game actually starts.
  const cues = await page.evaluateHandle(() => {
    const samples = [];
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      samples.push(this.buffer);
      return start.apply(this, args);
    };
    return samples;
  });
  const count = () => cues.evaluate(samples => samples.length);
  const clear = () => cues.evaluate(samples => { samples.length = 0; });
  await page.locator('label[title="Fast"]').click();
  expect(await count()).toBe(1);
  await clear();
  await page.keyboard.press('Escape');
  expect(await count()).toBe(1);
  await page.waitForTimeout(100);
  await page.keyboard.press('Escape');
  expect(await count(), 'Escape with nothing to cancel stays quiet').toBe(1);
  await page.keyboard.press('KeyR');
  await page.locator('canvas[data-tool]').click();
  await page.waitForTimeout(150);
  const putDown = await cues.evaluateHandle(samples => samples[0]);
  await clear();
  await page.keyboard.press('Escape');
  await expect.poll(game.toolInHand).toBe('road');
  expect(await count()).toBe(1);
  expect(await cues.evaluate((samples, sound) => samples[0] === sound, putDown)).toBe(true);
});

test('sound settings work by keyboard and carry over from town to menu', { tag: '@settings' }, async ({ page, game }) => {
  await page.locator('#settings-button').click();
  const sound = page.getByRole('region', { name: 'Sound' });
  const slider = name => sound.getByRole('slider', { name, exact: true });
  const frequency = sound.getByRole('combobox', { name: 'Music frequency' });
  const mute = page.locator('#settings-mute');
  const master = slider('Master');
  await expect(master).toHaveValue('80');
  await expect(slider('Music')).toHaveValue('25');
  await expect(slider('Environment')).toHaveValue('35');
  await expect(slider('Construction and interface')).toHaveValue('70');
  await expect(frequency).toHaveValue('occasional');
  await expect(frequency.locator('option')).toHaveText(['Off', 'Occasional', 'Regular', 'Continuous']);
  await game.shot('sound-desktop');

  await mute.check();
  await mute.press('Tab');
  await expect(master).toBeFocused();
  await master.press('ArrowRight');
  await expect(master).toHaveAttribute('aria-valuetext', '81%');
  await expect(sound.getByText('81%')).toBeVisible();
  await slider('Music').press('Home');
  await slider('Environment').press('End');
  await slider('Construction and interface').press('ArrowLeft');
  await frequency.selectOption('off');
  await expect(mute).toBeChecked();
  await page.locator('#settings-close').click();
  await page.keyboard.press('KeyM');
  await expect(mute).not.toBeChecked();

  await page.setViewportSize({ width: 320, height: 700 });
  await page.goto('/');
  await page.locator('#menu-settings').click();
  await expect(master).toHaveValue('81');
  await expect(slider('Music')).toHaveValue('0');
  await expect(slider('Environment')).toHaveValue('100');
  await expect(slider('Construction and interface')).toHaveValue('69');
  await expect(frequency).toHaveValue('off');
  await expect(mute).not.toBeChecked();
  await frequency.focus();
  expect(await page.locator('#settings, #general, #general *').evaluateAll(nodes =>
    nodes.filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.id || e.tagName))).toEqual([]);
  await game.shot('sound-narrow');
});

test('edit camera, picker and editing keys together and keep them after reload', { tag: '@settings' }, async ({page, game}) => {
  const change = async (action, key) => {
    await page.locator('[data-bind=' + action + ']').click();
    await page.keyboard.press(key);
  };
  await page.locator('#settings-button').click();
  await page.locator('#keys-tab').click();
  await change('turnRight', 'F4');
  await page.locator('#more-keys').click();
  await change('pick2', 'KeyE');
  await change('copy', 'KeyQ');
  await expect(page.locator('#key-status')).toContainText('Rotate left');
  await page.keyboard.press('0');
  await expect(page.locator('#key-status')).toContainText('Option 10');
  await page.keyboard.press('KeyZ');
  await change('undo', 'Control+KeyU');
  await change('stepBack', 'F3');
  await game.shot('editing-keys');
  await page.locator('#settings-close').click();
  await game.reloads(() => page.reload());
  await expect(page.locator('#turn-right')).toHaveAttribute('aria-keyshortcuts', 'F4 .');
  await expect(page.locator('#undo')).toHaveAttribute('aria-keyshortcuts', 'Control+U Meta+U');
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('KeyE');
  await expect(page.locator('input[name=junction][value="1"]')).toBeChecked();
  await page.keyboard.press('F3');
  await page.keyboard.press('KeyZ');
  await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'copy');
  await page.keyboard.press('F3');
  await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'look');
  await page.keyboard.press('F4');
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('roadwright.view'))?.angle)).toBeCloseTo(Math.PI/2);
});
