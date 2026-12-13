import { test, expect } from '@playwright/test';

// Chromium is muted by the test runner. Measure the game's signal just
// before it reaches the speakers, so a connected but silent mix fails.
async function measureSound(page, size = 2048) {
  await page.addInitScript(size => {
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...args) {
      if (to instanceof AudioDestinationNode) {
        const meter = this.context.createAnalyser();
        meter.fftSize = size;
        connect.call(this, meter);
        const data = new Float32Array(meter.fftSize);
        window.signal = () => {
          meter.getFloatTimeDomainData(data);
          return Math.max(...data.map(Math.abs));
        };
        window.soundContext = this.context;
      }
      return connect.call(this, to, ...args);
    };
  }, size);
}

test.describe('phone audio', () => {
  test.use({ hasTouch: true, isMobile: true });

  test('tapping a tool plays a recorded effect with music and ambience off', { tag: '@settings' }, async ({ page }) => {
    // Keep a short click in the meter long enough for the next poll.
    await measureSound(page, 32768);
    await page.addInitScript(() => {
      localStorage.setItem('roadwright.audio', JSON.stringify({ music: 0, environment: 0 }));
    });
    await page.goto('/?map=hamlet');
    await expect(page.locator('#clock-day')).not.toBeEmpty();
    // Give the recordings time to download even on a cold start.
    await expect(async () => {
      const tool = await page.locator('canvas[data-tool]').getAttribute('data-tool');
      await page.locator(tool === 'road' ? 'button[data-tool=look]' : 'button[data-tool=road]').tap();
      await expect.poll(() => page.evaluate(() => window.signal?.() ?? 0), { timeout: 800 }).toBeGreaterThan(0.001);
    }).toPass({ timeout: 5000 });
  });

  test('a touch can restart interrupted sound when pointer events cannot', { tag: '@settings' }, async ({ page }) => {
    await measureSound(page);
    await page.goto('/?map=hamlet');
    await page.locator('#pause').tap();
    const state = () => page.evaluate(() => window.soundContext?.state);
    await expect.poll(state).toBe('running');
    await page.evaluate(async () => {
      const context = window.soundContext;
      await context.suspend();
      // Model a browser that only accepts resume during touchend.
      const resume = context.resume.bind(context);
      context.resume = () => window.event?.type === 'touchend' ? resume() : Promise.reject();
    });
    await page.locator('#pause').tap();
    await expect.poll(state).toBe('running');
  });
});

test('the town, music and master mute respond to the player and tab visibility', { tag: '@settings' }, async ({ page }) => {
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await measureSound(page);
  const state = () => page.evaluate(() => window.soundContext?.state);
  const peak = () => page.evaluate(() => window.signal());
  await page.goto('/?map=hamlet');
  await expect(page.locator('#clock-day')).not.toBeEmpty();
  expect(await state()).toBeUndefined();
  await page.keyboard.press('Shift');
  await expect.poll(peak).toBeGreaterThan(0.0001);
  await page.keyboard.press('m');
  await expect.poll(state).toBe('suspended');
  await page.keyboard.press('m');
  await expect.poll(state).toBe('running');
  await expect.poll(peak).toBeGreaterThan(0.0001);
  const hide = hidden => page.evaluate(value => {
    Object.defineProperty(document, 'hidden', { value, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);
  await hide(true);
  await expect.poll(state).toBe('suspended');
  await hide(false);
  await expect.poll(state).toBe('running');
  await expect.poll(peak).toBeGreaterThan(0.0001);
  await page.locator('#settings-button').click();
  const environment = page.getByRole('slider', { name: /Environment/ });
  const volume = page.getByRole('slider', { name: /Music/ });
  const frequency = page.getByRole('combobox', { name: /Music frequency/ });
  await environment.press('Home');
  await expect.poll(peak).toBeLessThan(0.00001);
  await frequency.selectOption('continuous');
  await expect.poll(peak).toBeGreaterThan(0.001);
  await volume.press('Home');
  await expect.poll(peak).toBeLessThan(0.00001);
  await volume.press('End');
  await expect.poll(peak).toBeGreaterThan(0.001);
  await frequency.selectOption('off');
  await expect.poll(peak).toBeLessThan(0.00001);
  await environment.press('End');
  await expect.poll(peak).toBeGreaterThan(0.0001);
  expect(errors).toEqual([]);
});

test('a saved mute survives the first gesture and the shortcut can still start sound', { tag: '@settings' }, async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('roadwright-muted', '1');
    window.AudioContext = class extends AudioContext {
      constructor() {
        super();
        window.openedAudio = this;
      }
    };
  });
  await page.goto('/?map=hamlet');
  await expect(page.locator('#clock-day')).not.toBeEmpty();
  await page.keyboard.press('Space');
  await expect(page.locator('#mute')).toHaveAttribute('aria-pressed', 'true');
  expect(await page.evaluate(() => !!window.openedAudio)).toBe(false);
  await page.keyboard.press('m');
  await expect.poll(() => page.evaluate(() => window.openedAudio?.state)).toBe('running');
  await expect(page.locator('#mute')).toHaveAttribute('aria-pressed', 'false');
});
