import { writeFile } from 'node:fs/promises';
import { setTimeout as wait } from 'node:timers/promises';

/** The port the game is served on. */
export const port = Number(process.env.PORT ?? 4173);
export const baseURL = `http://localhost:${port}`;
/** How many times faster than the speed chosen the game plays on here, so
 *  that the check waits less: see `playFor`. */
const FASTER = 8;
/** The value of the normal speed. The speeds are 2, 4 and 8. */
const NORMAL = 2;
/** Whether no animation that ends is running in the page. Some run for
 *  ever, such as the pulse of the pause button, and do not count. */
const still = () => document.getAnimations().every(a => a.playState !== 'running' || a.effect?.getComputedTiming().endTime === Infinity);
/** The sizes of window the check looks at the game in. */
export const DESK = { name: 'desk', width: 1280, height: 717, deviceScaleFactor: 1, mobile: false };
export const PHONE = { name: 'phone', width: 400, height: 780, deviceScaleFactor: 2, mobile: true };
export const NARROW = { name: 'narrow', width: 320, height: 700, deviceScaleFactor: 2, mobile: true };

export const launchOptions = {
  executablePath: process.env.CHROME,
  channel: process.env.CHROME ? undefined : 'chromium',
  args: ['--mute-audio', '--enable-unsafe-swiftshader'],
};

/** Start in the first hamlet. Playwright gives each test a fresh page and storage. */
export async function openHamletPage(page, shots) {
  const problems = [];
  page.on('pageerror', error => problems.push(error.stack ?? error.message));
  page.on('console', message => {
    if (!['error', 'warning'].includes(message.type())) return;
    if (message.location().url.endsWith('/favicon.ico') && message.text().includes('404')) return;
    problems.push(message.text());
  });
  // Playwright cannot change touch support or pixel density on a live page.
  const cdp = await page.context().newCDPSession(page);
  /** Waits until `holds` is true in the page, for `most` ms at the most.
   *  A page that is still loading does not hold it yet. */
  const until = async (holds, most = 40000) => {
    try {
      await page.waitForFunction(holds, undefined, { timeout: most, polling: 50 });
      return true;
    } catch (error) {
      if (error.name === 'TimeoutError') return false;
      throw error;
    }
  };
  /** Waits for the page to draw `count` more frames. */
  const frames = (count = 2) => page.evaluate(async count => {
    while (count-- > 0) await new Promise(requestAnimationFrame);
  }, count);
  /** Waits until what moves on the page has stopped, such as a pin that
   *  pops up or a button that slides, and the frame after it is drawn. */
  const settle = async () => {
    await until(still, 5000);
    await frames();
  };
  /** Waits until the game has written its words again: the clock, the
   *  town and the panels are written every 10 frames, in `main.ts`. */
  const rewritten = () => frames(11);
  // Playwright's screenshot resets mobile emulation to the context's pixel density.
  let mobile = false;
  const picture = async () => mobile
    ? (await cdp.send('Page.captureScreenshot')).data
    : (await page.screenshot()).toString('base64');
  /** Takes a picture of the page, when pictures were asked for, in the
   *  folder `shots`. `after` is how long to let the game play first, ms:
   *  for traffic to come to a road, which nothing on the page tells of. */
  const shot = async (name, after = 0) => {
    if (!shots) return;
    await wait(after);
    await frames();
    await writeFile(`${shots}/${name}.png`, await picture(), 'base64');
    // Give viewers time to see the preview before the next click.
    if (process.env.ROADWRIGHT_VIDEO) await wait(1300);
  };
  const chips = () => page.locator('#note').evaluate(note => {
    if (note.hidden) return '(hidden)';
    const prefix = note.hasAttribute('data-refused') ? 'REFUSED ' : '';
    return prefix + [...note.children].map(chip => '[' + chip.textContent + ']').join(' ');
  });
  const budget = async () => Number((await page.locator('#glance-budget').textContent()).replace(/[$,]/g, ''));
  const toolInHand = () => page.locator('canvas[data-tool]').getAttribute('data-tool');
  const { mouse: pointer, keyboard } = page;
  const wheelAt = async ({ x, y }, deltaY) => {
    await pointer.move(x, y);
    await pointer.wheel(0, deltaY);
  };
  const rightDrag = async (from, to) => {
    await pointer.move(from.x, from.y);
    await pointer.down({ button: 'right' });
    await pointer.move(to.x, to.y);
    await pointer.up({ button: 'right' });
  };
  /** Picks a speed. Above the normal speed the game plays on FASTER times
   *  quicker still. */
  const speed = async (value) => {
    await page.locator(`input[name="speed"][value="${value}"]`).evaluate((input, pace) => {
      input.click();
      window.roadwrightPace = pace;
    }, value > NORMAL ? value * FASTER : undefined);
  };
  /** Plays on at `value` for as long as `ms` would at that speed, sped
   *  up FASTER times, then goes back to the normal speed. Game time is
   *  what is waited for here. */
  const playFor = async (value, ms) => {
    await speed(value);
    await wait(ms / FASTER);
    await speed(NORMAL);
  };
  /** Plays on at the fastest speed until `holds` is true in the page, for
   *  `most` ms at the most, then goes back to the normal speed. Gives
   *  whether it came true. */
  const playUntil = async (holds, most) => {
    await speed(8);
    const came = await until(holds, most);
    await speed(NORMAL);
    return came;
  };
  /** Plays on until the day's card shows, at midnight. */
  const nextCard = () => playUntil(() => document.querySelector('#day-card').getClientRects().length > 0, 45_000);
  /** Sets the size of the window to one of `DESK`, `PHONE` or `NARROW`. */
  const size = async ({ name, ...metrics }) => {
    mobile = metrics.mobile;
    await page.setViewportSize({ width: metrics.width, height: metrics.height });
    if (mobile) await cdp.send('Emulation.setDeviceMetricsOverride', metrics);
    else await cdp.send('Emulation.clearDeviceMetricsOverride');
    await settle();
  };
  /** Types a line into the console, which must be open, and gives what it
   *  says back. */
  const command = async (line) => {
    await keyboard.insertText(line);
    await keyboard.press('Enter');
    // The budget and milestones update on the next town report.
    await rewritten();
    return page.locator('#dev-console-log > :last-child').textContent();
  };
  /** Opens the console, types `line` in it and closes it again. */
  const commandOnce = async (line) => {
    await keyboard.press('Backquote');
    const said = await command(line);
    await keyboard.press('Backquote');
    return said;
  };
  /** Does `action`, which loads the page again, and waits until the game
   *  in the new page runs: its clock shows. A fixed wait would have to be
   *  long enough for the slowest load. */
  const reloads = async (action) => {
    await page.evaluate(() => { window.leaving = true; });
    await action();
    await page.waitForFunction(() => !window.leaving && !!document.querySelector('#clock-day')?.textContent, undefined, { timeout: 10_000 });
    await settle();
  };

  // The hamlet helpers aim at fixed positions on the north-up map.
  await page.addInitScript(() => {
    if (!localStorage.getItem('roadwright.view')) localStorage.setItem('roadwright.view', '{"flat":true}');
  });
  await page.goto('/?map=hamlet');
  await page.locator('#clock-day').filter({ hasText: /./ }).waitFor();
  return {
    cdp, wheelAt, frames, settle, rewritten, picture, shot, chips, budget, toolInHand, rightDrag,
    speed, NORMAL, playFor, playUntil, nextCard, size, command, commandOnce, reloads, problems,
  };
}
