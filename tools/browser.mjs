// Starts a headless Chrome on the game and gives the helpers that every
// part of the browser check drives it with, over the DevTools protocol.
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { setTimeout as wait } from 'node:timers/promises';

/** The port the game is served on. */
export const port = process.env.PORT ?? '4173';
/** How many times faster than the speed chosen the game plays on here, so
 *  that the check waits less: see `playFor`. */
const FASTER = 8;
/** The value of the normal speed. The speeds are 2, 4 and 8. */
const NORMAL = 2;
/** Whether no animation that ends is running in the page. Some run for
 *  ever, such as the pulse of the pause button, and do not count. */
const STILL = `document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getComputedTiming().endTime === Infinity)`;
/** The sizes of window the check looks at the game in. */
export const DESK = { name: 'desk', width: 1280, height: 717, deviceScaleFactor: 1, mobile: false };
export const PHONE = { name: 'phone', width: 400, height: 780, deviceScaleFactor: 2, mobile: true };
export const NARROW = { name: 'narrow', width: 320, height: 700, deviceScaleFactor: 2, mobile: true };

/** Opens the first hamlet in a Chrome of its own, driven through
 *  `debugPort`, with its profile in `dir`. Pictures are taken only if
 *  `shots`, in that folder. The problems found are kept in `problems`. */
export async function openBrowser({ dir, debugPort, shots }) {
  const problems = [];
  // The Chrome to drive: set CHROME to use another one.
  const chromePath = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  const chrome = spawn(chromePath, [
    '--headless=new', `--user-data-dir=${dir}`, '--no-first-run', '--mute-audio',
    '--enable-unsafe-swiftshader', '--window-size=1280,860', `--remote-debugging-port=${debugPort}`,
    `http://localhost:${port}/?map=hamlet`,
  ], { stdio: 'ignore' });

  let page;
  // Chrome can take a while to start on a busy machine.
  for (let i = 0; i < 400 && !page; i++) {
    await wait(100);
    try {
      const pages = await (await fetch(`http://localhost:${debugPort}/json`)).json();
      page = pages.find((p) => p.type === 'page' && p.url.includes(port));
    } catch {}
  }
  if (!page) {
    chrome.kill();
    throw new Error(`Chrome did not start on port ${debugPort}`);
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve) => ws.addEventListener('open', resolve));
  let next = 1;
  const pending = new Map();
  ws.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.id) pending.get(message.id)?.(message);
    if (message.method === 'Runtime.exceptionThrown')
      problems.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
    if (message.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(message.params.type))
      problems.push(message.params.args.map((a) => a.value ?? a.description).join(' '));
  });
  /** Counts a rule of the game that does not hold as a problem. */
  const expect = (holds, rule) => {
    if (!holds) problems.push(`check failed: ${rule}`);
  };
  const send = (method, params = {}) => new Promise((resolve) => {
    const id = next++;
    pending.set(id, resolve);
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) =>
    (await send('Runtime.evaluate', { expression, returnByValue: true })).result.result.value;
  /** Waits until `holds` is true in the page, for `most` ms at the most.
   *  A page that is still loading does not hold it yet. */
  const until = async (holds, most = 40000) => {
    for (const end = Date.now() + most; Date.now() < end; await wait(50)) {
      if (await evaluate(holds).catch(() => false)) return true;
    }
    return false;
  };
  /** Waits for the page to draw `count` more frames. */
  const frames = (count = 2) => send('Runtime.evaluate', {
    expression: `new Promise((done) => { let left = ${count}; const next = () => (--left > 0 ? requestAnimationFrame(next) : done()); requestAnimationFrame(next); })`,
    awaitPromise: true,
  });
  /** Waits until what moves on the page has stopped, such as a pin that
   *  pops up or a button that slides, and the frame after it is drawn. */
  const settle = async () => {
    await until(STILL, 5000);
    await frames();
  };
  /** Waits until the game has written its words again: the clock, the
   *  town and the panels are written every 10 frames, in `main.ts`. */
  const rewritten = () => frames(11);
  const picture = async () => (await send('Page.captureScreenshot', { format: 'png' })).result.data;
  /** Takes a picture of the page, when pictures were asked for, in the
   *  folder `shots`. `after` is how long to let the game play first, ms:
   *  for traffic to come to a road, which nothing on the page tells of. */
  const shot = async (name, after = 0) => {
    if (!shots) return;
    await wait(after);
    await frames();
    writeFileSync(`${shots}/${name}.png`, Buffer.from(await picture(), 'base64'));
  };
  const text = (selector) => evaluate(`document.querySelector('${selector}').textContent.trim().replace(/\\s+/g, ' ')`);
  const shown = (selector) => evaluate(`document.querySelector('${selector}').getClientRects().length > 0`);
  const pressed = (selector) => evaluate(`document.querySelector('${selector}').getAttribute('aria-pressed') === 'true'`);
  const press = (selector) => evaluate(`document.querySelector('${selector}').click()`);
  /** The middle of an element of the page, in the window. */
  const centre = (selector) =>
    evaluate(`(() => { const r = document.querySelector('${selector}').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  const announced = () => text('#announce');
  const chips = () => evaluate(`(() => { const n = document.querySelector('#note'); return n.hidden ? '(hidden)' : (n.hasAttribute('data-refused') ? 'REFUSED ' : '') + [...n.children].map((c) => '[' + c.textContent + ']').join(' '); })()`);
  /** The dollars the town has left, as the town at a glance says. */
  const budget = async () => Number((await text('#glance-budget')).replace(/[$,]/g, ''));
  /** The tool in hand: look, road, build, junction or bulldoze. */
  const toolInHand = () => evaluate(`document.querySelector('canvas').dataset.tool`);
  const mouse = (type, place, extra = {}) =>
    send('Input.dispatchMouseEvent', { type, ...place, button: 'left', buttons: type === 'mouseReleased' ? 0 : extra.buttons ?? 0, clickCount: 1, ...extra });
  // A real press on the middle of an element, as a finger or a mouse gives.
  const tap = async (selector) => {
    const place = await centre(selector);
    await mouse('mousePressed', place, { buttons: 1 });
    await mouse('mouseReleased', place);
  };
  /** Moves the mouse onto the middle of an element of the page. */
  const hover = async (selector) => mouse('mouseMoved', await centre(selector), { button: 'none' });
  /** Moves the map with the right button, from one place in the window to another. */
  const rightDrag = async (from, to) => {
    await mouse('mousePressed', from, { button: 'right', buttons: 2 });
    await mouse('mouseMoved', to, { button: 'right', buttons: 2 });
    await mouse('mouseReleased', to, { button: 'right' });
  };
  /** Presses a key, and holds it down `hold` ms. Keys held move the map
   *  by how long they are held, so that wait is the point of it. */
  const key = async (key, code, modifiers = 0, hold = 0) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, modifiers, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0) });
    if (hold) await wait(hold);
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, modifiers });
  };
  /** Picks a speed. Above the normal speed the game plays on FASTER times
   *  quicker still. */
  const speed = async (value) => {
    const picked = await evaluate(`(() => {
      const input = document.querySelector('input[name="speed"][value="${value}"]');
      input?.click();
      window.roadwrightPace = ${value > NORMAL ? value * FASTER : 'undefined'};
      return Boolean(input);
    })()`);
    expect(picked, `the game has a speed of ${value}`);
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
  const nextCard = () => playUntil(`document.querySelector('#day-card').getClientRects().length > 0`, 45000);
  /** Sets the size of the window to one of `DESK`, `PHONE` or `NARROW`. */
  const size = async ({ name, ...metrics }) => {
    await send('Emulation.setDeviceMetricsOverride', metrics);
    await settle();
  };
  /** Types a line into the console, which must be open, and gives what it
   *  says back. */
  const command = async (line) => {
    const lines = await evaluate(`window.typed = true; document.querySelector('#dev-console-log').childElementCount`);
    await send('Input.insertText', { text: line });
    await key('Enter', 'Enter');
    // Until the console answers, or the page goes, as on `restart`.
    await until(`!window.typed || document.querySelector('#dev-console-log').childElementCount > ${lines}`, 5000);
    // The budget and the milestones it may change are words of the town.
    await rewritten();
    return evaluate(`document.querySelector('#dev-console-log').lastElementChild?.textContent ?? ''`);
  };
  /** Opens the console, types `line` in it and closes it again. */
  const commandOnce = async (line) => {
    await key('`', 'Backquote');
    const said = await command(line);
    await key('`', 'Backquote');
    return said;
  };
  /** Does `action`, which loads the page again, and waits until the game
   *  in the new page runs: its clock shows. A fixed wait would have to be
   *  long enough for the slowest load. */
  const reloads = async (action) => {
    await evaluate('window.leaving = true');
    await action();
    await until(`!window.leaving && !!document.querySelector('#clock-day')?.textContent`, 10000);
    await settle();
  };

  await send('Runtime.enable');
  // Every part starts from a page that has loaded.
  await until(`!!document.querySelector('#clock-day')?.textContent`, 20000);
  return {
    send, evaluate, until, frames, settle, rewritten, wait, expect, picture, shot, text, shown, pressed, press,
    centre, hover, announced, chips, budget, toolInHand, mouse, tap, rightDrag, key, speed, NORMAL, playFor,
    playUntil, nextCard, size, command, commandOnce, reloads, port, problems,
    close: () => chrome.kill(),
  };
}
