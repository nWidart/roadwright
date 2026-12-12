import { checkDesktop } from './desktop-browser.mjs';
// Drives headless Chrome over the DevTools protocol through the restyled
// game: the country, the tools and their overlays, at two window sizes.
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { setTimeout as wait } from 'node:timers/promises';
import { checkLetters } from './letters-check.mjs';
import { LANES } from './letter-towns.mjs';
import { checkBrush } from './brush-check.mjs';
import { checkShortRoads } from './short-roads-check.mjs';

const [dir, only] = process.argv.slice(2);
// The port the game is served on, and the one Chrome is driven through.
const port = process.env.PORT ?? '4173';
const debugPort = process.env.DEBUG_PORT ?? '9333';
// How many times faster than the speed chosen the game plays on here, so
// that the check waits less: see `playFor`.
const FASTER = 8;
// The Chrome to drive: set CHROME to use another one.
const chromePath = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const chrome = spawn(chromePath, [
  '--headless=new', `--user-data-dir=${dir}/chrome-profile`, '--no-first-run', '--mute-audio',
  '--enable-unsafe-swiftshader', '--window-size=1280,860', `--remote-debugging-port=${debugPort}`,
  `http://localhost:${port}/?map=hamlet`,
], { stdio: 'ignore' });

try {
  let page;
  // Chrome can take a while to start on a busy machine.
  for (let i = 0; i < 160 && !page; i++) {
    await wait(250);
    try {
      const pages = await (await fetch(`http://localhost:${debugPort}/json`)).json();
      page = pages.find((p) => p.type === 'page' && p.url.includes(port));
    } catch {}
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve) => ws.addEventListener('open', resolve));
  let next = 1;
  const pending = new Map();
  const problems = [];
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
    for (let waited = 0; waited < most; waited += 200) {
      if (await evaluate(holds).catch(() => false)) return true;
      await wait(200);
    }
    return false;
  };
  /** Does `action`, which loads the page again, and waits until the game
   *  in the new page runs: its clock shows. A fixed wait would have to be
   *  long enough for the slowest load. */
  const reloads = async (action) => {
    await evaluate('window.leaving = true');
    await action();
    await until(`!window.leaving && !!document.querySelector('#clock-day')?.textContent`, 10000);
    await wait(300);
  };
  const picture = async () => (await send('Page.captureScreenshot', { format: 'png' })).result.data;
  const shot = async (name) => writeFileSync(`${dir}/${name}.png`, Buffer.from(await picture(), 'base64'));
  const chips = () => evaluate(`(() => { const n = document.querySelector('#note'); return n.hidden ? '(hidden)' : (n.hasAttribute('data-refused') ? 'REFUSED ' : '') + [...n.children].map((c) => '[' + c.textContent + ']').join(' '); })()`);
  const roadNotes = () => evaluate(`(document.querySelector('#road-notes').hidden ? 'zoomed out: ' : '') + [...document.querySelectorAll('#road-notes p')].map((p) => (p.style.visibility === 'hidden' ? '(under) ' : '') + '[' + p.textContent + ']').join(' ')`);
  // The panels on the right of the window: only one shows at a time.
  const panels = async () => {
    const open = await evaluate(`['#inspector', '#building-panel', '#junction-panel', '#phases'].filter((id) => { const e = document.querySelector(id); return e && !e.hidden && e.getClientRects().length; }).join(' ') || '(none)'`);
    if (open.includes(' ')) problems.push(`panels open together: ${open}`);
    return open;
  };
  const press = (selector) => evaluate(`document.querySelector('${selector}').click()`);
  const shown = (selector) => evaluate(`document.querySelector('${selector}').getClientRects().length > 0`);
  const pressed = (selector) => evaluate(`document.querySelector('${selector}').getAttribute('aria-pressed') === 'true'`);
  const text = (selector) => evaluate(`document.querySelector('${selector}').textContent.trim().replace(/\\s+/g, ' ')`);

  await send('Runtime.enable');
  // Every tool new again, so that the help line shows its hints.
  await evaluate('localStorage.clear()');
  await reloads(() => send('Page.reload'));

  // The camera, kept in step with the page: fitted at first, then zoomed.
  // A new game has no roads, so `fitMap` in `main.ts` frames the starting
  // tile of the hamlet, `Tiles::around` in `maps::hamlet`, out to 0.42 of
  // its size each way from its middle.
  const [width, height] = [await evaluate('innerWidth'), await evaluate('innerHeight')];
  const room = Math.max(120, height - 70 - 150);
  const TILE = { x: 220, y: 480, size: 1040 };
  const half = 0.42 * TILE.size;
  const [left, top, right, bottom] = [TILE.x - half, TILE.y - half, TILE.x + half, TILE.y + half];
  const camera = { zoom: Math.min(width / (right - left + 200), room / (bottom - top + 200)) };
  camera.x = width / 2 - camera.zoom * (left + right) / 2;
  camera.y = 70 + room / 2 - camera.zoom * (top + bottom) / 2;
  const at = (x, y) => ({ x: camera.x + x * camera.zoom, y: camera.y + y * camera.zoom });
  const mouse = (type, place, extra = {}) =>
    send('Input.dispatchMouseEvent', { type, ...place, button: 'left', buttons: type === 'mouseReleased' ? 0 : extra.buttons ?? 0, clickCount: 1, ...extra });
  const move = (x, y, extra) => mouse('mouseMoved', at(x, y), { button: 'none', ...extra });
  /** The modifiers of keys held with the mouse. */
  const [ALT, SHIFT] = [1, 8];
  /** Clicks a place on the map, with `modifiers` held. */
  const click = async (x, y, modifiers = 0) => {
    await move(x, y, { modifiers });
    await mouse('mousePressed', at(x, y), { buttons: 1, modifiers });
    await mouse('mouseReleased', at(x, y), { modifiers });
  };
  /** Fingers down at `points` on the map, or lifted with none. */
  const touch = (type, points) =>
    send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ ...at(x, y), id })) });
  // A real press on the middle of an element, as a finger or a mouse gives.
  const tap = async (selector) => {
    const place = await evaluate(`(() => { const r = document.querySelector('${selector}').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
    await mouse('mousePressed', place, { buttons: 1 });
    await mouse('mouseReleased', place);
  };
  const zoomAt = async (x, y, deltaY) => {
    const place = at(x, y);
    await send('Input.dispatchMouseEvent', { type: 'mouseWheel', ...place, deltaX: 0, deltaY });
    camera.zoom = Math.min(40, Math.max(0.2, camera.zoom * Math.exp(-deltaY * 0.0015)));
    camera.x = place.x - x * camera.zoom;
    camera.y = place.y - y * camera.zoom;
  };
  /** Presses a key, and holds it down `hold` ms. */
  const key = async (key, code, modifiers = 0, hold = 0) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, modifiers, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0) });
    if (hold) await wait(hold);
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, modifiers });
  };
  /** The value of the normal speed. The speeds are 2, 4 and 8. */
  const NORMAL = 2;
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
   *  up FASTER times, then goes back to the normal speed. */
  const playFor = async (value, ms) => {
    await speed(value);
    await wait(ms / FASTER);
    await speed(NORMAL);
  };

  /** Zooms about a place on the map, which must be in the window, and
   *  drags it to the middle of the window. */
  const focus = async (x, y, deltaY) => {
    await zoomAt(x, y, deltaY);
    await rightDrag(at(x, y), { x: width / 2, y: 70 + room / 2 - 30 });
    await wait(500);
  };

  const announced = () => text('#announce');
  /** Whether no two dots of the lanes panel overlap, so each can be
   *  clicked. */
  const dotsApart = () => evaluate(`(() => {
    const dots = [...document.querySelectorAll('#junction-panel .handle')].map((d) => d.getBoundingClientRect());
    return dots.every((a, i) => dots.slice(i + 1).every((b) =>
      Math.hypot(a.x + a.width / 2 - b.x - b.width / 2, a.y + a.height / 2 - b.y - b.height / 2) >= (a.width + b.width) / 2 - 1));
  })()`);
  const optionsShown = () => evaluate(`[...document.querySelectorAll('#options .choice')].filter((c) => c.getClientRects().length).map((c) => (c.querySelector('input').checked ? '*' : '') + (c.dataset.name ?? c.textContent.trim()) + (c.dataset.lock ? ' (locked)' : '')).join(' | ') + ' || ' + (document.querySelector('#caption').hidden ? '' : document.querySelector('#caption').textContent)`);
  /** Moves the mouse onto the middle of an element of the page. */
  const centre = (selector) =>
    evaluate(`(() => { const r = document.querySelector('${selector}').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  const hover = async (selector) => {
    const [x, y] = await centre(selector);
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' });
  };
  const tip = () => evaluate(`(() => { const t = document.querySelector('#tip'); return t.matches(':popover-open') ? [...t.children].map((c) => c.textContent).join(' / ') : '(hidden)'; })()`);
  /** Whether the options strip fits on its two lines without scrolling. */
  const stripFits = () => evaluate(`(() => { const row = document.querySelector('.options-row'); return Math.round(document.querySelector('#options').getBoundingClientRect().height) + ' px high, ' + (row.scrollWidth > row.clientWidth ? 'scrolls' : 'fits'); })()`);
  /** Lays out a grid with the Grid mode of the road tool: a click on its
   *  corner, a click at the end of its first side, and the pointer to how
   *  far it reaches across, clicked too if `build`. */
  const grid = async (corner, side, across, build = true) => {
    await click(...corner);
    await click(...side);
    await move(...across);
    if (build) await click(...across);
  };
  const drag = async (points) => {
    await move(...points[0]);
    await mouse('mousePressed', at(...points[0]), { buttons: 1 });
    for (const point of points.slice(1)) await move(...point, { buttons: 1, button: 'left' });
    await mouse('mouseReleased', at(...points.at(-1)));
  };

  /** Says what was found, for the run to end on. */
  const tellProblems = () => {
    console.log('problems  :', problems.length ? problems : 'none');
    if (problems.length) process.exitCode = 1;
  };
  /** Moves the map with the right button, from one place in the window to another. */
  const rightDrag = async (from, to) => {
    await mouse('mousePressed', from, { button: 'right', buttons: 2 });
    await mouse('mouseMoved', to, { button: 'right', buttons: 2 });
    await mouse('mouseReleased', to, { button: 'right' });
    camera.x += to.x - from.x;
    camera.y += to.y - from.y;
  };
  /** The dollars the town has left, as the town at a glance says. */
  const budget = async () => Number((await text('#glance-budget')).replace(/[$,]/g, ''));
  /** The tool in hand: look, road, build, junction or bulldoze. */
  const toolInHand = () => evaluate(`document.querySelector('canvas').dataset.tool`);
  const letters = () =>
    checkLetters({ send, evaluate, expect, shot, text, shown, key, tap, mouse, rightDrag, chips, speed, NORMAL, budget, toolInHand, wait, until, playFor, reloads, port });
  const shortRoads = () => checkShortRoads({ send, evaluate, expect, shot, key, mouse, chips, wait, port });
  const brush = () => checkBrush({ send, evaluate, expect, shot, key, mouse, chips, wait, port });
  if (only === 'scenarios') {
    const { checkScenarios } = await import('./scenario-browser.mjs');
    await checkScenarios({ send, evaluate, expect, shot, text, shown, key, mouse, wait, until, reloads, press, speed, port });
  } else if (only === 'settings') {
    const { checkSettings } = await import('./settings-browser.mjs');
    await checkSettings({ send, evaluate, expect, shot, text, key, tap, press, toolInHand, reloads });
  } else if (only === 'library') {
    const { checkLibrary } = await import('./library-check.mjs');
    await checkLibrary({ dir, send, evaluate, expect, shot, text, shown, tap, wait, until, reloads, port });
  } else if (only === 'desktop' || only === 'sandbox') {
    const check = only === 'desktop' ? checkDesktop : (await import('./sandbox-browser.mjs')).checkSandbox;
    await check({ click, mouse, budget, send, evaluate, expect, shot, text, shown, key, speed, wait, until, reloads, port, press, tap });
  }
  if (['scenarios', 'settings', 'library', 'desktop', 'sandbox'].includes(only)) {
    tellProblems();
    chrome.kill();
    process.exit();
  }

  // The letters, the short roads or the brush alone, for a short run:
  // `letters`, `short` or `brush` after the folder.
  if (only === 'letters' || only === 'short' || only === 'brush') {
    await ({ letters, short: shortRoads, brush })[only]();
    tellProblems();
    chrome.kill();
    process.exit();
  }

  // The camera most of the check works at. It works between 60 m west and
  // 600 m east, and from 335 m to 720 m south: that is put to the right of
  // the cards at the top left and above the bars of the tools at the
  // bottom.
  const FRAME = { zoom: 0.9, x: 400 + 60 * 0.9, y: 90 - 335 * 0.9 };
  /** Zooms about the place in the middle of the window to the zoom of
   *  `FRAME`, and drags the map to where `FRAME` has it. */
  const frame = async () => {
    const [x, y] = [(width / 2 - camera.x) / camera.zoom, (300 - camera.y) / camera.zoom];
    await zoomAt(x, y, Math.log(camera.zoom / FRAME.zoom) / 0.0015);
    await rightDrag(at(x, y), { x: FRAME.x + x * FRAME.zoom, y: FRAME.y + y * FRAME.zoom });
    await wait(300);
  };
  /** Types a line into the console, which must be open, and gives what it
   *  says back. */
  const command = async (line) => {
    await send('Input.insertText', { text: line });
    await key('Enter', 'Enter');
    await wait(500);
    return evaluate(`document.querySelector('#dev-console-log').lastElementChild?.textContent ?? ''`);
  };
  /** Opens the console, types `line` in it and closes it again. */
  const commandOnce = async (line) => {
    await key('`', 'Backquote');
    const said = await command(line);
    await key('`', 'Backquote');
    return said;
  };
  /** What the chips say the change costs, in dollars. */
  const costShown = (said) => Number(/\[\$([\d,]+)\]/.exec(said)?.[1].replace(/,/g, ''));

  // A new game: the starting tile of the hamlet with no roads on it, money
  // to build with, and the cards of Level 1 to put up.
  console.log('start     :', await text('#clock'), '|', await text('#town'));
  await shot('town-0');
  const start = await budget();
  console.log('budget    :', await text('#stats-button'));
  expect(start === 6000, 'a new game starts with $6,000');
  expect(!(await shown('#deck-tray')), 'the deck waits for Build');
  await key('b', 'KeyB');
  const cards = await evaluate(`[...document.querySelectorAll('.deck-card')].filter((c) => c.getClientRects().length).map((c) => c.textContent.trim().replace(/\\s+/g, ' '))`);
  console.log('deck      :', cards.join(' | '));
  expect(cards.length > 0, 'a new game shows the cards of Level 1');
  // The Build tool puts up the card picked: B goes on to the next card.
  const cardPicked = () => text('#caption');
  const firstCard = await cardPicked();
  await key('b', 'KeyB');
  const secondCard = await cardPicked();
  console.log('cards     :', firstCard, '->', secondCard);
  expect(firstCard !== '' && secondCard !== '' && firstCard !== secondCard, 'B goes from one card of the deck to the next');
  await key('v', 'KeyV');
  // Roads and levels that wait for a bigger town say when they unlock.
  await key('r', 'KeyR');
  await key('3', 'Digit3');
  const lockedKey = await announced();
  await key('PageUp', 'PageUp');
  const raise = await announced();
  console.log('locked    :', lockedKey, '|', raise);
  expect(/Unlocks at City Level \d/.test(lockedKey), 'a road for a later level says when it unlocks');
  expect(/Unlocks at City Level \d/.test(raise), 'raised roads wait for a later level');
  await key('Escape', 'Escape');
  await key('v', 'KeyV');

  // Free build, and every road and building unlocked, through the console:
  // the check builds more than a new game can pay for or has unlocked. The
  // part of the check about the console looks at what the commands say.
  await key('`', 'Backquote');
  await command('free on');
  await command('unlock');
  await key('`', 'Backquote');
  // The lanes of the letter towns, drawn straight with Shift held. Each
  // starts on open ground, and all but the first end on a lane laid
  // before them.
  for (const [from, to] of LANES) {
    if ((await toolInHand()) !== 'road') await key('r', 'KeyR');
    await evaluate(`document.querySelector('#announce').textContent = ''`);
    await click(...from, SHIFT);
    await click(...to, SHIFT);
    expect((await announced()).startsWith('Road built'), `a lane goes up from ${from} to ${to}`);
    await key('Escape', 'Escape');
  }
  await key('v', 'KeyV');
  await frame();
  await shot('town-lanes');

  // The budget: roads cost money. With free build off, and $300 left, a
  // road can cost too much.
  /** Opens the town's numbers, flips the free-build switch as a player
   *  would, and closes them. */
  const flipFreeBuild = async () => {
    if (!(await shown('#stats'))) await press('#stats-button');
    await wait(200);
    await tap('#free-build');
    await wait(200);
    await press('#stats-button');
  };
  const isPaused = () => evaluate(`document.querySelector('#pause').getAttribute('aria-pressed') === 'true'`);
  await flipFreeBuild();
  await commandOnce(`budget ${300 - start}`);
  const crew = await budget();
  console.log('budget    :', await text('#glance-budget'));
  expect(crew === 300, 'the console takes money away');
  await key('r', 'KeyR');
  await click(330, 570);
  await move(420, 570);
  const affordable = await chips();
  const cost = costShown(affordable);
  console.log('cost      :', affordable);
  expect(cost > 0, 'a road being drawn shows what it costs');
  await shot('pay-1-cost');
  // A road the town cannot pay for: shown as one that cannot be built, with
  // why. A click builds nothing and leaves the road being drawn.
  await move(650, 575);
  const short = await chips();
  console.log('short     :', short);
  expect(short.startsWith('REFUSED') && short.includes(`You have $${crew} left`), 'a road that costs too much is refused, with why');
  await shot('pay-2-short');
  // The switch flipped from the keyboard, with the pointer left where it
  // is: the preview is shown again for the budget as it is now.
  await press('#free-build');
  await wait(400);
  const freed = await chips();
  await press('#free-build');
  await wait(400);
  console.log('pointer still:', freed, '|', await chips());
  expect(!freed.startsWith('REFUSED') && !/\$/.test(freed) && (await chips()) === short,
    'the preview follows the switch while the pointer is still');
  await click(650, 575);
  await move(420, 570);
  console.log('refused   :', await announced(), '|', await chips());
  expect((await announced()).startsWith('Costs') && (await chips()) === affordable && (await budget()) === crew,
    'a refused click builds nothing and leaves the road being drawn');
  await click(420, 570);
  await key('Escape', 'Escape');
  console.log('built     :', await announced(), '|', await text('#glance-budget'));
  expect((await budget()) === crew - cost, 'a road built takes the cost shown from the budget');
  // The other tools that make roads, and the one that takes them away.
  await key('p', 'KeyP');
  await move(375, 585);
  console.log('parallel  :', await chips());
  expect(costShown(await chips()) > 0, 'a parallel road shows what it costs');
  await key('g', 'KeyG');
  await grid([430, 380], [560, 380], [560, 520], false);
  console.log('grid      :', await chips());
  expect(/\$/.test(await chips()), 'a grid shows what it costs, or that it costs too much');
  await key('Escape', 'Escape');
  await key('Escape', 'Escape');
  await key('g', 'KeyG');
  await key('i', 'KeyI');
  await move(275, 470);
  console.log('roundabout:', await chips());
  expect(/\$/.test(await chips()), 'a roundabout shows what it costs, or that it costs too much');
  await key('x', 'KeyX');
  await move(375, 570);
  console.log('bulldoze  :', await chips());
  expect(/\[\+\$\d+\]/.test(await chips()), 'the bulldozer shows what a road gives back');
  await key('v', 'KeyV');
  await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced(), '|', await text('#glance-budget'));
  expect((await budget()) === crew, 'undo gives the money back');
  // A finger taps with no move before it: the note read out is the one
  // for where it tapped, not for where the pointer was last.
  await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  const fingerTap = async (x, y) => {
    await touch('touchStart', [[x, y]]);
    await touch('touchEnd', []);
  };
  await key('r', 'KeyR');
  await fingerTap(330, 570);
  await fingerTap(650, 575);
  console.log('tap short :', await announced());
  const tapShort = await announced();
  expect(tapShort.startsWith('Costs $') && tapShort.includes(`You have $${crew} left`), 'a tap on a road end that costs too much says so');
  await key('Escape', 'Escape');
  await send('Emulation.setTouchEmulationEnabled', { enabled: false });
  await key('v', 'KeyV');
  await press('#stats-button');
  await wait(200);
  console.log('numbers   :', await text('#budget'));
  expect((await text('#budget')).includes('a day pays nothing'), 'the numbers say what free build does, before a day has ended');
  await shot('pay-3-numbers');
  await press('#stats-button');
  // Free build, through its switch: no budget and no cost. It is on for the
  // rest of the check.
  await flipFreeBuild();
  console.log('free build:', await text('#glance-budget'), '|', await announced());
  expect((await text('#glance-budget')) === 'Free build', 'with free build on the glance says so');
  await key('r', 'KeyR');
  await click(330, 570);
  await move(650, 575);
  console.log('free road :', await chips());
  expect(!(await chips()).startsWith('REFUSED') && !/\$/.test(await chips()), 'with free build on a road shows no cost');
  await shot('pay-4-free-build');
  await key('Escape', 'Escape');
  await key('v', 'KeyV');

  // Closer in on the hamlet.
  await focus(215, 470, -250);
  await shot('town-1');

  // The Build tool: the kinds of building along its strip, and the models
  // of the kind picked.
  /** Picks the Build tool, a kind of building, 0 homes, 1 shops, 2 offices
   *  or 3 production, and its `model`th model. */
  const pickBuilding = async (kind, model = 1) => {
    if ((await toolInHand()) !== 'build') await key('b', 'KeyB');
    await press(`#build-kinds input[value="${kind}"]`);
    await key(String(model), `Digit${model}`);
  };
  await pickBuilding(0);
  console.log('build     :', await optionsShown());
  console.log('strip     :', await stripFits());
  await hover('#build-models label:has(input[value="1"])');
  await wait(150);
  console.log('tip soon  :', await tip());
  await wait(250);
  console.log('tip       :', await tip(), '| help', await evaluate(`getComputedStyle(document.querySelector('#help')).visibility`));
  expect((await tip()).startsWith('Medium residential'), 'a model of building has a tooltip');
  await hover('#build-models label:has(input[value="2"])');
  console.log('tip next  :', await tip());
  await shot('strip-build-tip');
  await hover('#build-kinds label:has(input[value="2"])');
  await wait(100);
  await shot('strip-build-tabs-tip');
  await move(345, 520);
  await wait(150);
  console.log('tip gone  :', await tip());
  console.log('help      :', await text('#help'));
  await move(345, 520);
  console.log('home      :', await chips());
  expect((await chips()).startsWith('[Small residential]'), 'a home beside a road shows what it is');
  await move(300, 395);
  console.log('no road   :', await chips());
  expect((await chips()).startsWith('REFUSED') && (await chips()).includes('beside a road'), 'a building away from the roads is refused, with why');
  await pickBuilding(2);
  console.log('offices   :', await optionsShown());
  await move(268, 565);
  console.log('office    :', await chips());
  await shot('town-2');
  await click(268, 565);
  console.log('built     :', await announced(), '| undo disabled', await evaluate(`document.querySelector('#undo').getAttribute('aria-disabled')`));
  expect((await announced()) === 'Small office built', 'a click puts up the building');
  await move(268, 565);
  console.log('again     :', await chips());
  expect((await chips()).startsWith('REFUSED'), 'a building cannot go up where one stands');
  await pickBuilding(1);
  console.log('shops     :', await optionsShown());
  await move(120, 450);
  console.log('shop      :', await chips());
  await shot('town-3');
  await pickBuilding(0, 2);
  console.log('homes     :', await optionsShown());
  // A row of homes up the east side of the north lane.
  const lane = (share) => [140 + 70 * share + 16, 500 - 165 * share + 4];
  const row = [];
  for (let share = 0.2; share <= 0.97; share += 0.01) row.push(lane(share));
  await drag(row);
  console.log('row       :', await announced(), '|', await text('#town'));
  await move(60, 420);
  await wait(300);
  await shot('town-4');
  await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced(), '| redo disabled', await evaluate(`document.querySelector('#redo').getAttribute('aria-disabled')`));
  await key('y', 'KeyY', 2);
  console.log('redo      :', await announced());
  // A grid laid over the row: the preview shows the buildings in its way,
  // and undo puts them back.
  await key('r', 'KeyR');
  await key('g', 'KeyG');
  await grid([250, 440], [250, 360], [180, 360], false);
  const gridHomes = await chips();
  console.log('grid homes:', gridHomes);
  expect(/\[\d+ buildings? removed\]/.test(gridHomes), 'a grid laid over homes shows the buildings in its way');
  await shot('room-1-grid-over-homes-preview');
  await click(180, 360);
  console.log('grid built:', await announced(), '|', await text('#town'));
  await move(60, 420);
  await wait(300);
  await shot('room-2-grid-over-homes-after');
  await key('z', 'KeyZ', 2);
  console.log('grid undo :', await announced());
  await shot('room-3-grid-over-homes-undone');
  await key('g', 'KeyG');

  await key('x', 'KeyX');
  await move(285, 558);
  console.log('bulldoze  :', await chips());
  await shot('town-5');
  await click(285, 558);
  console.log('removed   :', await announced());
  await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced());
  await key('v', 'KeyV');
  await click(285, 558);
  console.log('inspector :', await text('#inspector-name'), '|', (await text('#inspector-text')).slice(0, 80));
  // A home of the row: its panel, with what it needs and who lives there.
  await click(...lane(0.5));
  console.log('home panel:', await text('#building-name'), '|', (await text('#bp-needs')).slice(0, 120));
  expect((await text('#building-name')).startsWith('Medium residential') && (await panels()) === '#building-panel', 'a click on a home shows its panel');
  await shot('card-1-building');
  await tap('.bp-tab:nth-child(2)');
  await wait(300);
  const rows = await evaluate(`document.querySelectorAll('#bp-people .bp-open').length`);
  console.log('residents :', rows, '|', await evaluate(`document.querySelector('#bp-people .bp-open')?.ariaLabel ?? '(none)'`));
  expect(rows > 0 || (await text('#bp-people .bp-empty')) === 'Nobody lives here yet.', 'a home lists its people, or says it has none');
  await shot('card-2-building-residents');
  if (rows > 0) {
    // A resident opens in the inspector, which goes back to the home.
    const name = await evaluate(`document.querySelector('#bp-people .bp-name').firstChild.textContent`);
    await tap('#bp-people .bp-open');
    await wait(300);
    console.log('resident  :', await text('#inspector-back'), '|', await text('#inspector-name'));
    expect((await panels()) === '#inspector' && (await text('#inspector-name')).startsWith(name) && (await text('#inspector-back')).includes('Medium residential'), 'a resident in the list opens in the inspector, with a way back');
    await shot('card-3-resident');
    await key('Escape', 'Escape');
    expect((await panels()) === '#building-panel' && (await evaluate(`document.querySelector('.bp-tab[aria-selected="true"]').textContent`)).startsWith('Residents'), 'Escape goes back from a resident to their home, on its residents');
  }
  // The same panel on a phone: it fits, on either tab.
  await send('Emulation.setDeviceMetricsOverride', { width: 400, height: 780, deviceScaleFactor: 2, mobile: true });
  await wait(500);
  const panelFits = `(() => { const e = document.querySelector('#building-panel'); const r = e.getBoundingClientRect(); return !e.hidden && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && e.scrollWidth <= e.clientWidth; })()`;
  for (const tab of [1, 2]) {
    await evaluate(`document.querySelector('.bp-tab:nth-child(${tab})').click()`);
    await wait(300);
    const fits = await evaluate(panelFits);
    console.log('phone     : building panel fits, tab', tab, fits);
    expect(fits, `a building panel fits a phone, on tab ${tab}`);
    await shot(`card-${3 + tab}-phone-building`);
  }
  await send('Emulation.clearDeviceMetricsOverride');
  await wait(500);
  // Back out, to where the roads below are drawn.
  await frame();

  // The road tool's grid and parallel modes, and its guide lines.
  await key('r', 'KeyR');
  console.log('panels    :', await panels(), '(after Look)');
  console.log('roads     :', await optionsShown());
  console.log('strip     :', await stripFits());
  await hover('#road-options label:has(input[value="2"])');
  await wait(400);
  await shot('strip-road-tip');
  await hover('#road-options label:has(input[value="1"])');
  console.log('road tip  :', await tip());
  await move(430, 380);
  await key('g', 'KeyG');
  console.log('grid      :', await optionsShown());
  console.log('help      :', await text('#help'));
  await move(430, 380);
  console.log('grid start:', await chips());
  await grid([430, 380], [560, 380], [560, 520], false);
  console.log('grid drag :', await chips());
  expect(/\[2 blocks\]/.test(await chips()), 'a grid laid out over 130 m has 2 blocks');
  await shot('tools-1-grid');
  await click(560, 520);
  console.log('selected  : "' + (await evaluate('getSelection().toString()')) + '"');
  console.log('grid built:', await announced());
  expect((await announced()) === 'Grid built', 'the third click builds the grid');
  await move(600, 380);
  await shot('tools-2-grid-built');
  await key('z', 'KeyZ', 2);
  console.log('grid undo :', await announced());
  await key('y', 'KeyY', 2);
  await key('p', 'KeyP');
  console.log('parallel  :', await optionsShown());
  await move(200, 520);
  console.log('beside    :', await chips());
  await shot('tools-3-parallel');
  await click(200, 520);
  await move(120, 640);
  await shot('tools-4-parallel-built');
  console.log('built     :', await announced());
  console.log('new roads :', await roadNotes());
  // A grid of one-way roads: the streets inside it are one-way, every
  // other one running the other way, and the roads round it two-way.
  await key('g', 'KeyG');
  await press('#road-groups input[value="1"]');
  await grid([-60, 380], [40, 380], [40, 480]);
  console.log('one-way   :', await announced());
  await move(-20, 330);
  await shot('tools-5-one-way-grid');
  await press('#road-groups input[value="0"]');
  await key('g', 'KeyG');
  // Back to single roads: one drawn towards the line on from the main
  // street's east end sticks to it. The east end of the main street
  // heads along its last piece, from (275, 470) to (400, 500).
  await click(520, 640);
  const east = [125 / Math.hypot(125, 30), 30 / Math.hypot(125, 30)];
  const ahead = [400 + east[0] * 110 + 3, 500 + east[1] * 110 - 3];
  await move(...ahead);
  console.log('guide     :', await chips());
  await shot('tools-6-guide');
  await key('Escape', 'Escape');
  // A round loop: from the end of a street, with the pointer behind it,
  // one click builds three quarters of a circle, as more than one piece
  // of road, and one undo takes it all away.
  /** How long the chips say the road is, or the piece under the bulldozer, m. */
  const lengthSaid = (said) => Number(/\[(?:Remove )?(\d+) m/.exec(said)?.[1]);
  // Drawn as big smooth curves: the curve mode that a new game starts in
  // draws a short rounded turn and a straight leg instead, with no radius
  // held. It stays on through the slip roads below. Alt is held, so that
  // nothing snaps and the loop is where the clicks put it.
  await press('input[name="road-curve"][value="1"]');
  await click(450, 640, ALT);
  await click(500, 640, ALT);
  await move(470, 670, { modifiers: ALT });
  const loop = await chips();
  console.log('loop      :', loop);
  const [, loopRadius, loopTurn] = (/\[Radius (\d+) m, (\d+)°\]/.exec(loop) ?? []).map(Number);
  expect(loopTurn > 180, 'a road bends round past a half circle to a pointer behind its start');
  await shot('tools-7-loop');
  await click(470, 670, ALT);
  await key('Escape', 'Escape');
  console.log('loop built:', await announced());
  // Close in, to see that it is round, with no bump where two pieces meet.
  await zoomAt(512, 716, -600);
  await move(560, 620);
  await wait(500);
  await shot('tools-8-loop-built');
  // A quarter of the way round the circle the loop is on.
  const quarter = [500 + loopRadius, 640 + loopRadius];
  await key('x', 'KeyX');
  await move(...quarter);
  const piece = await chips();
  console.log('loop piece:', piece);
  expect(lengthSaid(piece) > 0 && lengthSaid(piece) < lengthSaid(loop) / 2, 'a loop is built as more than one piece of road');
  await key('z', 'KeyZ', 2);
  await move(quarter[0] + 1, quarter[1]);
  console.log('loop undo :', await announced(), '|', await chips());
  expect(!(await chips()).includes('Remove'), 'one undo takes the whole loop away');
  // The street it started from goes too, to leave the land as it was.
  await key('z', 'KeyZ', 2);
  // A radius held with H: the road that carries on from a street is the
  // arc of that radius, on the side of the pointer. The note and the tool
  // bar say the radius, and the keys and the buttons beside the toggle
  // change it. It stays held until H lets go of it. Drawn close in, on the
  // open ground beside where the loop was.
  const HOLD = [350, 600];
  await key('r', 'KeyR');
  await click(HOLD[0], HOLD[1]);
  await click(HOLD[0] + 30, HOLD[1]);
  await key('h', 'KeyH');
  const holdOn = await pressed('#hold');
  await move(HOLD[0] + 60, HOLD[1] + 25);
  const heldChips = await chips();
  const heldBar = await text('#hold-radius');
  const heldHelp = await text('#help');
  console.log('held      :', heldChips, '|', heldBar, '|', await optionsShown(), '||', heldHelp);
  await hover('#hold');
  await wait(600);
  console.log('hold tip  :', await tip());
  await move(HOLD[0] + 60, HOLD[1] + 25);
  await shot('hold-1-preview');
  await key(']', 'BracketRight');
  await key(']', 'BracketRight');
  const larger = `${await text('#hold-radius')} ${await chips()}`;
  await key('[', 'BracketLeft');
  const stepBack = await text('#hold-radius');
  await tap('#hold-less');
  await move(HOLD[0] + 60, HOLD[1] + 25);
  const smaller = `${await text('#hold-radius')} ${await chips()}`;
  await tap('#hold-more');
  await move(HOLD[0] + 22, HOLD[1] + 68);
  const round = await chips();
  console.log('held steps:', larger, '|', stepBack, '|', smaller, '|', round);
  await shot('hold-2-round');
  await click(HOLD[0] + 22, HOLD[1] + 68);
  console.log('built     :', await announced());
  await key('Escape', 'Escape');
  const heldOn = await pressed('#hold');
  await move(HOLD[0] - 20, HOLD[1] - 20);
  await wait(500);
  await shot('hold-3-built');
  await key('h', 'KeyH');
  const letGo = !(await pressed('#hold'));
  // The land as it was, and the bulldozer in hand again.
  await key('z', 'KeyZ', 2);
  await key('z', 'KeyZ', 2);
  await key('x', 'KeyX');
  expect(holdOn && heldBar === '30 m', 'H holds a radius of 30 m the first time, and the tool bar says it');
  expect(/\[Radius 30 m, \d+°\]/.test(heldChips), 'a road that carries on with a radius held says that radius and its turn in the note');
  expect(/H: .*\[ \]: /.test(heldHelp), 'the help of the road tool names the keys of the hold');
  expect(larger.startsWith('40 m') && larger.includes('[Radius 40 m,'), '] makes the radius held larger by a step');
  expect(stepBack === '35 m' && smaller.startsWith('30 m') && smaller.includes('[Radius 30 m,'), '[ and the minus button make the radius held smaller by a step');
  expect(/\[Radius 35 m, \d+°\]/.test(round), 'the plus button makes the radius held larger by a step');
  expect(heldOn && letGo, 'the hold stays on from one road to the next, until H turns it off');
  await zoomAt(512, 716, 600);
  await wait(500);
  await key('r', 'KeyR');
  await key('Escape', 'Escape');
  await key('v', 'KeyV');

  // An on-ramp: a one-way road drawn onto the junction where a one-way road
  // carries on, before and after it is built.
  await key('r', 'KeyR');
  await key('r', 'KeyR');
  await key('1', 'Digit1');
  console.log('one-way   :', await optionsShown());
  await move(330, 570);
  console.log('ramp main :', await chips());
  await click(330, 570);
  await click(420, 570);
  console.log('ramp main :', await announced(), await chips());
  await click(510, 570);
  await key('Escape', 'Escape');
  await zoomAt(421, 571, -300);
  await wait(400);
  await click(360, 590);
  await move(421, 571);
  console.log('on-ramp   :', await chips());
  await shot('lanes-3-on-ramp');
  await click(421, 571);
  console.log('ramp built:', await announced());
  await move(470, 620);
  await shot('lanes-4-on-ramp-built');

  // Slip roads: a one-way road drawn off the side of a street, out to the
  // right of its traffic, and one drawn onto it. The street gains a lane
  // beside each.
  /** Takes the road tool, at the group of roads named `group`. R steps
   *  through the groups. */
  const roadGroup = async (group) => {
    for (let tries = 0; tries < 4 && !(await optionsShown()).includes(`*${group} |`); tries++) await key('r', 'KeyR');
  };
  /** Picks the first road of the group, two-way or one-way. */
  const firstRoad = async (group) => {
    await roadGroup(group);
    await key('1', 'Digit1');
  };
  await firstRoad('Two-way');
  await click(395, 612);
  await click(520, 612);
  await key('Escape', 'Escape');
  console.log('street    :', await announced());
  await firstRoad('One-way');
  await click(500, 613);
  await move(522, 630);
  console.log('off slip  :', await chips());
  await shot('slip-1-off-preview');
  await click(522, 630);
  console.log('built     :', await announced());
  // The add lane tool, pointed from further back along the street into the
  // lane beside the slip road, would make that lane longer. Then the road
  // carries on from the end of the slip road, as it did.
  await key('e', 'KeyE');
  await click(410, 616);
  await move(490, 616);
  const extend = await chips();
  console.log('extend    :', extend);
  await shot('slip-1b-extend-preview');
  await key('Escape', 'Escape');
  await key('e', 'KeyE');
  await click(522, 630);
  expect(extend.startsWith('[Extend lane'), 'the add lane tool pointed into the lane beside a slip road makes that lane longer');
  await click(400, 643);
  await move(440, 613);
  console.log('on slip   :', await chips());
  await shot('slip-2-on-preview');
  await click(440, 613);
  console.log('built     :', await announced());
  await move(470, 650);
  await wait(1500);
  await shot('slip-3-built');
  // With the lane turned off, a slip road leaves straight from the kerb
  // lane: its preview says so, and the street keeps the lanes it had on
  // both sides of it.
  await key('l', 'KeyL');
  await click(425, 611);
  await move(402, 598);
  console.log('no lane   :', await chips());
  expect(/Slip road off, no lane/.test(await chips()), 'a slip road drawn with the lane turned off says that it adds no lane');
  await click(402, 598);
  console.log('built     :', await announced());
  await key('Escape', 'Escape');
  await firstRoad('Two-way');
  await key('u', 'KeyU');
  for (const x of [410, 433]) {
    await move(x, 612);
    expect(/Already 1\+1 lanes/.test(await chips()), 'a slip road drawn with the lane turned off leaves the road the lanes it had');
  }
  await key('u', 'KeyU');
  await firstRoad('One-way');
  await key('l', 'KeyL');
  await move(470, 650);
  await wait(500);
  await shot('slip-4-no-lane');
  // Off the far side, to the left of the traffic there, it is no slip road.
  await click(430, 611);
  await move(470, 596);
  console.log('wrong side:', await chips());
  await key('Escape', 'Escape');
  // A flipped one-way road runs towards its first click: pulled out of the
  // side of a street and back against the traffic, it is a slip road on.
  await firstRoad('Two-way');
  await click(415, 525);
  await click(510, 525);
  await key('Escape', 'Escape');
  await firstRoad('One-way');
  await key('f', 'KeyF');
  const flipOn = await pressed('#flip');
  await click(465, 526);
  await move(435, 543);
  const flippedSlip = await chips();
  const oneWayHelp = await text('#help');
  console.log('flipped   :', flippedSlip, '||', oneWayHelp);
  await shot('slip-5-flipped-preview');
  await click(435, 543);
  console.log('built     :', await announced());
  await key('Escape', 'Escape');
  await move(470, 500);
  await shot('slip-6-flipped-built');
  expect(flipOn && flippedSlip.includes('Slip road on'), 'F flips a one-way road: pulled out of a street and back, it is a slip road on');
  expect(!(await pressed('#flip')), 'the flip ends with the road');
  expect(/F: .* L: /.test(oneWayHelp), 'the help of a one-way road names the flip key and the slip lane key');
  await zoomAt(421, 571, 300);
  await wait(400);
  await key('r', 'KeyR');
  await key('1', 'Digit1');
  await key('v', 'KeyV');

  await press('input[name="road-curve"][value="0"]');

  // The lanes panel at the T junction in the middle of the hamlet: every
  // connection through it. A lane in is picked with a click on its dot,
  // a way out of it cut with a click and put back with another.
  await key('j', 'KeyJ');
  await key('1', 'Digit1');
  console.log('junction  :', await text('#help'));
  await move(275, 470);
  console.log('point     :', await chips());
  await click(275, 470);
  console.log('panel     :', await text('#junction-panel'));
  console.log('panels    :', await panels());
  console.log('links     :', await evaluate(`document.querySelectorAll('#junction-panel .link').length`));
  expect(await dotsApart(), 'no two dots of the lanes panel overlap');
  expect(await evaluate(`document.querySelector('#junction-panel').getBoundingClientRect().bottom < document.querySelector('#help').getBoundingClientRect().top`),
    'the junction panel stops above the help line');
  await shot('junction-1-panel');
  /** Clicks the middle of an element of the panel. */
  const clickOn = async (selector) => {
    await hover(selector);
    await tap(selector);
  };
  const ways = () => evaluate(`document.querySelectorAll('#junction-panel .way[aria-checked="true"]').length + ' on, ' + document.querySelectorAll('#junction-panel .way[aria-checked="false"]').length + ' off'`);
  await clickOn('#junction-panel .handle');
  console.log('picked    :', await text('#junction-panel .picked-name'), '|', await ways());
  await shot('junction-1-picked');
  console.log('drawing   :', await evaluate(`(() => { const r = document.querySelector('#junction-panel svg').getBoundingClientRect(); return Math.round(r.width) + ' px across'; })()`));
  await hover('#junction-panel .way[aria-checked="true"] .ring');
  await wait(100);
  console.log('hover on  :', await text('#junction-panel .how'));
  await shot('junction-1-cut-hover');
  await clickOn('#junction-panel .way[aria-checked="true"] .ring');
  console.log('cut       :', await announced(), '|', await ways());
  await hover('#junction-panel .way[aria-checked="false"] .ring');
  await wait(100);
  console.log('hover off :', await text('#junction-panel .how'));
  await shot('junction-1-connect-hover');
  await clickOn('#junction-panel .way[aria-checked="false"] .ring');
  console.log('connected :', await announced(), '|', await ways());
  console.log('state     :', await text('#junction-panel .state'));
  await evaluate(`[...document.querySelectorAll('#junction-panel button')].find((b) => b.textContent === 'Back to default').click()`);
  console.log('default   :', await announced(), '|', await text('#junction-panel .state'));
  // Esc lets go of the lane, then puts the panel away, then the tool.
  await key('Escape', 'Escape');
  console.log('let go    :', await text('#junction-panel .how'));
  await key('Escape', 'Escape');
  console.log('panels    :', await panels());
  await key('Escape', 'Escape');

  // The lanes panel where the slip road leaves the street: every lane in
  // and every connection can be told apart and clicked.
  await key('j', 'KeyJ');
  await key('1', 'Digit1');
  await click(500, 613);
  console.log('fork lanes:', await evaluate(`document.querySelectorAll('#junction-panel .handle').length`), 'lanes in |',
    await evaluate(`document.querySelectorAll('#junction-panel .link').length`), 'connections');
  expect(await dotsApart(), 'no two dots of the lanes panel overlap at a slip road');
  await shot('slip-3-lanes');
  await key('Escape', 'Escape');
  await key('Escape', 'Escape');

  // Let the town grow into its new jobs.
  await playFor(8, only === "quick" ? 4000 : 15000);
  // Half a day on, drivers have tried the roads built today.
  await shot('new-roads-tried');
  console.log('new roads :', await roadNotes());
  if (only !== "quick") await playFor(8, 30000);
  console.log('later     :', await text('#clock'), '|', await text('#town'));

  // The upgrade mode of the road tool: roads that are there changed to the
  // kind chosen by a drag along them.
  const along = (points, steps = 12) =>
    points.slice(1).flatMap(([x, y], index) => {
      const [fromX, fromY] = points[index];
      return Array.from({ length: steps }, (_, step) => [
        fromX + ((x - fromX) * (step + 1)) / steps,
        fromY + ((y - fromY) * (step + 1)) / steps,
      ]);
    });
  const hold = async (points) => {
    await move(...points[0]);
    await mouse('mousePressed', at(...points[0]), { buttons: 1 });
    for (const point of points.slice(1)) await move(...point, { buttons: 1, button: 'left' });
  };
  const mainStreet = along([[150, 498], [275, 470], [392, 495]]);
  await roadGroup('Two-way');
  await key('u', 'KeyU');
  await key('2', 'Digit2');
  console.log('upgrade   :', await optionsShown());
  console.log('help      :', await text('#help'));
  await move(200, 488);
  console.log('hover     :', await chips());
  // With free build off for a moment, the upgrade shows what it costs: the
  // difference between the street and the avenue.
  await flipFreeBuild();
  await move(200, 488);
  console.log('its cost  :', await chips());
  expect(/\$/.test(await chips()), 'an upgrade shows what it costs, or that it costs too much');
  await flipFreeBuild();
  await move(200, 488);
  // Homes stand along the main street: widening it pushes them back, with
  // the people in them, and undo puts them where they were.
  await shot('upgrade-1-street-with-homes');
  console.log('homes     :', await text('#town'));
  await hold(mainStreet);
  console.log('avenue    :', await chips());
  await shot('upgrade-1-avenue-homes-preview');
  await mouse('mouseReleased', at(...mainStreet.at(-1)));
  console.log('released  :', await announced(), '|', await text('#town'));
  await move(240, 440);
  await wait(3000);
  await shot('upgrade-1-avenue-homes-after');
  await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced(), '|', await text('#town'));
  // Nothing stands beside the grid: its long east side becomes an avenue.
  const gridSide = along([[558, 395], [558, 505]], 24);
  await hold(gridSide);
  console.log('avenue    :', await chips());
  await shot('upgrade-2-avenue-preview');
  await mouse('mouseReleased', at(...gridSide.at(-1)));
  console.log('released  :', await announced());
  // The main street made one-way, west, with its traffic on it.
  await focus(250, 480, -300);
  await key('r', 'KeyR');
  await key('1', 'Digit1');
  await hold(mainStreet.toReversed());
  console.log('one-way   :', await chips());
  await shot('upgrade-3-one-way-preview');
  await mouse('mouseReleased', at(...mainStreet[0]));
  console.log('released  :', await announced(), '|', await text('#town'));
  await move(240, 440);
  await wait(2000);
  await shot('upgrade-4-built-with-traffic');
  await move(200, 487);
  console.log('click     :', await chips());
  await click(200, 487);
  console.log('turned    :', await announced(), '|', await text('#town'));
  await key('z', 'KeyZ', 2);
  await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced(), '|', await text('#town'));
  await move(240, 440);
  await wait(1000);
  await shot('upgrade-5-undone');
  await frame();
  await key('r', 'KeyR');
  await key('1', 'Digit1');
  await key('Escape', 'Escape');

  // The junction tool: lights where the middle street of the grid meets
  // its north side, and their phases,
  // signs where the north lane meets the main street, and a roundabout.
  await key('j', 'KeyJ');
  console.log('junction  :', await optionsShown());
  console.log('help      :', await text('#help'));
  await hover('#junction-items label:has(input[value="2"])');
  await wait(400);
  console.log('stop tip  :', await tip());
  // A close-up has its place in the middle of the window, dragged there
  // with the right button, and zooms about it. Zooming back out drags it
  // back, so the camera is the same after as before.
  const middle = { x: width / 2, y: 330 };
  let away = null;
  const closeUp = async (x, y, deltaY = -600) => {
    if (deltaY < 0) {
      away = at(x, y);
      await rightDrag(away, middle);
    }
    await zoomAt(x, y, deltaY);
    if (deltaY > 0) await rightDrag(middle, away);
  };
  // The roads out of town: a motorway, one carriageway each way, and a
  // country road that joins it, which gets a yield sign. Taken down again
  // with undo.
  await key('r', 'KeyR');
  /** Chooses the radio button of `name` with `value`, as a click would. */
  const pick = (name, value) =>
    evaluate(`(() => { const c = document.querySelector('input[name="${name}"][value="${value}"]'); c.checked = true; c.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  /** The value of the radio button of `name` that is chosen. */
  const checkedValue = (name) => evaluate(`document.querySelector('input[name="${name}"]:checked').value`);
  const [roadBefore, groupBefore, modeBefore] = [await checkedValue('road-type'), await checkedValue('road-group'), await checkedValue('road-mode')];
  await pick('road-mode', 'road');
  await roadGroup('Out of town');
  console.log('out of town:', await optionsShown());
  await shot('roads-out-of-town-menu');
  const outOfTown = [
    ['2', [-150, 780], [600, 780]],
    ['2', [600, 810], [-150, 810]],
    ['1', [-60, 690], [-60, 780]],
  ];
  let builtOutOfTown = 0;
  for (const [road, from, to] of outOfTown) {
    await key(road, `Digit${road}`);
    await evaluate(`document.querySelector('#announce').textContent = ''`);
    await click(...from, SHIFT);
    await click(...to, SHIFT);
    const built = (await announced()).startsWith('Road built');
    expect(built, `an out-of-town road goes up from ${from} to ${to}`);
    builtOutOfTown += built;
    await key('Escape', 'Escape');
  }
  await key('v', 'KeyV');
  await closeUp(-60, 780);
  await wait(500);
  await shot('roads-out-of-town');
  await closeUp(-60, 780, 600);
  for (let n = 0; n < builtOutOfTown; n++) await key('z', 'KeyZ', 2);
  console.log('undo      :', await announced());
  await key('r', 'KeyR');
  await pick('road-group', groupBefore);
  await pick('road-type', roadBefore);
  await pick('road-mode', modeBefore);
  await key('j', 'KeyJ');

  await key('2', 'Digit2');
  await move(494, 380);
  console.log('lights    :', await chips());
  await click(494, 380);
  const button = (label) => `[...document.querySelectorAll('#phases button')].find((b) => b.textContent === '${label}')`;
  console.log('put up    :', await announced(), '|', await evaluate(`document.querySelector('#phases').open`));
  console.log('panels    :', await panels());
  await playFor(4, 3000);
  console.log('phases    :', await evaluate(`[...document.querySelectorAll('#phases .phase h3, #phases .phase .warn:not([hidden])')].map((e) => e.textContent).join(' | ')`));
  expect(await until(`[...document.querySelectorAll('#phases .phase-demand')].some(p =>
    p.textContent.includes('Peak') && p.textContent.includes('% used') && p.textContent.includes('of cycle'))`),
    'a phase distinguishes the measured queue peak and green use from the planned share');
  await shot('junction-2-phases-worked-out');
  // A lane given green in the first phase as well: a clash with the
  // traffic already going, which the card warns of.
  await evaluate(`(() => { const card = document.querySelector('#phases .phase'); const red = [...card.querySelectorAll('.handle')].find((h) => h.getAttribute('fill') !== '#3fbf5a'); red.dispatchEvent(new MouseEvent('click', { bubbles: true })); })()`);
  console.log('toggled   :', await evaluate(`[...document.querySelectorAll('#phases .warn')].filter((w) => !w.hidden).length`), 'warnings');
  await evaluate(`${button('+ Add phase')}.click()`);
  console.log('added     :', await evaluate(`document.querySelectorAll('#phases .phase').length`), 'phases |', await text('#phases .cycle'));
  expect(await evaluate("Array.from(document.querySelectorAll('#phases .phase-demand')).some(p => p.textContent.includes('All red'))"), 'an empty phase has no green');
  await shot('junction-2-phases');
  const safe = await evaluate(`(() => { const b = [...document.querySelectorAll('#phases .warn:not([hidden]) button')][0]; b?.click(); return Boolean(b); })()`);
  if (!safe) problems.push('no Work out safe phases button on a clashing phase');
  console.log('worked out:', await evaluate(`document.querySelectorAll('#phases .phase').length`), 'phases |', await announced());
  await evaluate(`document.querySelector('#phases').close()`);
  await wait(50);
  console.log('closed    :', await panels(), '| focus', await evaluate(`document.activeElement.textContent`));
  // The lanes of the junction with lights, a lane picked.
  await key('1', 'Digit1');
  await click(494, 380);
  await clickOn('#junction-panel .handle:nth-of-type(2)');
  console.log('lit lanes :', await text('#junction-panel .state'), '|', await text('#junction-panel .picked-name'), '|', await ways());
  await shot('junction-2-lanes-lit');
  await key('Escape', 'Escape');
  await key('Escape', 'Escape');
  await key('2', 'Digit2');
  await evaluate(`document.querySelector('#inspector-close').click()`);
  await playFor(4, 4000);
  await closeUp(494, 380);
  await move(530, 440);
  await shot('junction-3-lights');
  await closeUp(494, 380, 600);
  /** Points the tool at each of `places` in turn and clicks the first where
   *  its chips do not refuse and say `wanted`. */
  /** What the place `clickFirst` clicked said before the click. */
  let firstSaid = '';
  const clickFirst = async (label, places, wanted) => {
    for (const [x, y] of places) {
      await move(x, y);
      const said = await chips();
      if (!said.startsWith('REFUSED') && said.includes(wanted)) {
        console.log(label.padEnd(10), ':', x, y, said);
        firstSaid = said;
        await click(x, y);
        console.log(label.padEnd(10), ':', await announced());
        return [x, y];
      }
    }
    console.log(label.padEnd(10), ': nowhere');
    return null;
  };
  await key('3', 'Digit3');
  await clickFirst('stop', [[160, 500], [165, 497]], 'Put up');
  await key('4', 'Digit4');
  await clickFirst('yield', [[120, 500], [120, 505], [125, 495], [145, 480], [148, 482], [150, 475], [135, 515]], 'Put up');
  // Signs are undone one at a time, and done again.
  await key('z', 'KeyZ', 2);
  console.log('sign undo :', await announced(), '|', await chips());
  await key('y', 'KeyY', 2);
  console.log('sign redo :', await announced(), '|', await chips());
  await playFor(4, 4000);
  await closeUp(140, 500);
  await move(100, 470);
  await shot('junction-4-signs');
  await closeUp(140, 500, 600);
  // The main street marked as a priority road by hand, end to end: the
  // diamond shows where a road gives way to it. Taken off again with undo.
  await key('5', 'Digit5');
  console.log('priority  :', await optionsShown());
  const marked = await clickFirst('priority', [[210, 486], [205, 488], [215, 484], [200, 490]], 'Make it a priority road');
  if (marked) {
    await closeUp(275, 470);
    await move(...marked);
    console.log('marked    :', await chips());
    expect((await chips()).includes('Take the priority road off'), 'the road marked shows as a priority road');
    await shot('junction-4-priority-road');
    await closeUp(275, 470, 600);
    await key('z', 'KeyZ', 2);
    console.log('undo      :', await announced());
  }
  await key('i', 'KeyI');
  console.log('roundabout:', await optionsShown());
  // Each size over the same junction: small, the usual one, two lanes.
  const ringsAcross = [];
  for (const size of ['1', '3', '2']) {
    await key(size, `Digit${size}`);
    await move(494, 380);
    const said = await chips();
    console.log(`size ${size}    :`, said);
    ringsAcross[Number(size)] = Number(/(\d+) m across/.exec(said)?.[1]);
    if (size === '3') await shot('layout-two-lane-preview');
  }
  expect(ringsAcross[1] < ringsAcross[2] && ringsAcross[2] < ringsAcross[3], 'a small roundabout is smaller than the usual one, and one of two lanes larger');
  // Turn lanes over the same junction, and a T-junction on a road.
  await key('4', 'Digit4');
  await move(494, 380);
  const turnLanes = await chips();
  console.log('turn lanes:', turnLanes);
  expect(/\d turn lanes?/.test(turnLanes), 'turn lanes over a junction say how many');
  await shot('layout-turn-lanes-preview');
  await key('5', 'Digit5');
  await move(333, 482);
  const tJunction = await chips();
  console.log('t-junction:', tJunction);
  expect(/T-junction/.test(tJunction), 'a T-junction on a road says what it is');
  await shot('layout-t-junction-preview');
  await key('2', 'Digit2');
  const around = await clickFirst('roundabout', [[494, 520], [494, 380], [275, 470]], 'Roundabout here');
  if (around) {
    await key('v', 'KeyV');
    await playFor(8, 10000);
    await closeUp(...around);
    await shot('junction-5-roundabout');
    // The ring made of avenues, dragged round against its traffic: it stays
    // one-way, with two lanes, and its arrows all go round the same way.
    const radius = Number(/(\d+) m across/.exec(firstSaid)?.[1] ?? 40) / 2;
    const ring = Array.from({ length: 80 }, (_, step) => {
      const angle = 0.3 + (1.9 * Math.PI * step) / 79;
      return [around[0] + radius * Math.cos(angle), around[1] + radius * Math.sin(angle)];
    });
    await roadGroup('Two-way');
    // U turns the upgrade mode on, or off if it is on already.
    const mode = `document.querySelector('input[name="road-mode"]:checked').value`;
    if ((await evaluate(mode)) !== 'upgrade') await key('u', 'KeyU');
    await key('2', 'Digit2');
    await hold(ring);
    console.log('ring      :', await chips());
    expect(/one-way, 1 lane → one-way, 2 lanes/.test(await chips()), 'a ring made of avenues stays one-way');
    await shot('junction-6-ring-avenue-preview');
    await mouse('mouseReleased', at(...ring.at(-1)));
    console.log('released  :', await announced());
    await key('v', 'KeyV');
    await wait(2000);
    await shot('junction-7-ring-avenue-built');
    await key('z', 'KeyZ', 2);
    console.log('undo      :', await announced());
    await key('r', 'KeyR');
    await key('1', 'Digit1');
    await key('v', 'KeyV');
    await closeUp(...around, 600);
  }
  await key('v', 'KeyV');

  // The Clear brush takes only the cars and trucks under it off the road,
  // not every car in town: a stroke over open country leaves them all. It
  // waits for some to be out, then pauses, so that no car comes or goes.
  // The tests of the simulation check what it does take.
  const carsOnRoad = async () => Number(/(\d+) cars/.exec(await text('#town'))?.[1] ?? 0);
  await speed(8);
  await until(`/[1-9]\\d* cars/.test(document.querySelector('#town').textContent)`);
  await speed(NORMAL);
  await press('#pause');
  await clickOn('[data-tool="clear"]');
  // The words of the town catch up a few times a second.
  await wait(500);
  const carsBefore = await carsOnRoad();
  // Over the hills at the bottom left of the window, in pixels, then on
  // the map.
  const country = [[80, 600], [300, 600], [300, 520], [80, 520]];
  await drag(country.map(([x, y]) => [(x - camera.x) / camera.zoom, (y - camera.y) / camera.zoom]));
  await wait(300);
  const carsAfter = await carsOnRoad();
  console.log('clear     :', await toolInHand(), '|', carsBefore, '->', carsAfter, 'cars |', await text('#help'));
  expect((await toolInHand()) === 'clear', 'the Clear button takes the Clear brush in hand');
  expect(carsBefore > 0 && carsAfter === carsBefore, 'a stroke of the Clear brush over open country leaves every car');
  await key('v', 'KeyV');
  await press('#pause');

  // Fingers: a tap builds, and two fingers move the map and build nothing.
  await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  const standing = () => text('#town');
  await key('b', 'KeyB');
  await key('1', 'Digit1');
  await evaluate(`document.querySelector('#announce').textContent = ''`);
  await touch('touchStart', [[60, 530]]);
  await touch('touchStart', [[60, 530], [120, 560]]);
  for (let step = 1; step <= 8; step++) await touch('touchMove', [[60 - 2 * step, 530], [120 + 2 * step, 560]]);
  await touch('touchEnd', []);
  console.log('pinch     : announced "' + (await announced()) + '"');
  // A long press on a button shows its tooltip and chooses nothing; a tap
  // chooses.
  const pressOn = async (selector, ms) => {
    const [x, y] = await centre(selector);
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 0 }] });
    await wait(ms);
    const shown = await tip();
    await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await wait(100);
    return shown;
  };
  const second = '#build-models label:has(input[value="1"])';
  const isChosen = () => evaluate(`document.querySelector('${second} input').checked`);
  const longTip = await pressOn(second, 550);
  const longChose = await isChosen();
  console.log('long press:', longTip, '| chosen', longChose, '| after', await tip());
  expect(longTip.startsWith('Medium residential') && !longChose, 'a long press on a tile shows its tooltip and chooses nothing');
  await pressOn(second, 50);
  const tapChose = await isChosen();
  console.log('tap       : chosen', tapChose, '|', await tip());
  expect(tapChose, 'a tap on a tile chooses it');
  const toolTip = await pressOn('[data-tool="junction"]', 550);
  const toolAfter = await toolInHand();
  console.log('tool press:', toolTip, '| tool', toolAfter);
  expect(toolTip.startsWith('Junction') && toolAfter === 'build', 'a long press on a tool shows its tooltip and picks nothing');
  await key('v', 'KeyV');

  await send('Emulation.setTouchEmulationEnabled', { enabled: false });
  // Used a few times, a tool says no more; the ? button brings it back.
  const worn = await text('#help');
  console.log('worn help :', '"' + worn + '"');
  expect(worn === '', 'the Look hint is gone after a few uses');
  await evaluate(`document.querySelector('#hints').click()`);
  const back = await text('#help');
  console.log('hints back:', back, '|', await announced());
  expect(back.startsWith('Click a road, car, building or letter') && back === await announced(), 'the ? button shows and announces the Look hint');
  // The road tool picked again and again in Grid mode wears out the Grid
  // hint, not the hint of single roads.
  const gridHint = [];
  await key('r', 'KeyR');
  await evaluate(`document.querySelector('input[name="road-mode"][value="grid"]').click()`);
  for (let use = 1; use <= 4; use++) {
    if (use > 1) await key('r', 'KeyR');
    gridHint.push(await text('#help'));
    await key('v', 'KeyV');
  }
  console.log('grid hint :', gridHint.map((said) => (said ? 'shown' : 'gone')).join(', '));
  expect(gridHint.slice(0, 3).every((said) => said.startsWith('Click corner')) && gridHint[3] === '', 'the Grid hint shows for 3 uses of Grid');
  await key('r', 'KeyR');
  await evaluate(`document.querySelector('input[name="road-mode"][value="road"]').click()`);
  const roadHint = await text('#help');
  console.log('road hint :', roadHint);
  expect(roadHint.startsWith('Click to start'), 'the hint of single roads is not worn out by Grid');
  await key('v', 'KeyV');
  await shot('town-6');
  // Right up close, for the look of the buildings.
  await focus(200, 470, -700);
  await shot('town-close');
  await focus(275, 560, -1);
  await shot('town-close-2');
  await zoomAt(275, 560, 700);
  await wait(400);
  await evaluate(`document.querySelector('input[name="overlay"][value="mood"]').click()`);
  await wait(400);
  console.log('overlay   :', await evaluate(`document.querySelector('#overlay-key').getAttribute('aria-label') + ': ' + document.querySelector('#overlay-key').textContent`));
  await shot('town-7');
  await evaluate(`document.querySelector('input[name="overlay"][value="none"]').click()`);

  // Rings over the junctions where drivers lose the most time, and the list
  // of them under the town. A click in the list moves the camera there, so
  // this comes after everything that clicks on the map.
  await zoomAt(210, 470, 500);
  await wait(800);
  console.log('lost time :', await text('#lost-time') || '(none)');
  await shot('lost-1-rings-and-list');
  await evaluate(`document.querySelector('#lost-time button')?.click()`);
  await wait(600);
  await shot('lost-2-camera-on-the-worst');
  // The buttons are kept while the list changes, so the focus stays.
  await evaluate(`document.querySelector('#lost-time button')?.focus()`);
  await playFor(8, 3000);
  console.log('lost list :', await evaluate(`[...document.querySelectorAll('#lost-time button')].map((b) => b.ariaLabel).join(' | ')`),
    '| focus kept:', await evaluate(`!!document.activeElement?.closest('#lost-time')`));

  // The town at a glance opens the rest of its numbers; paused, the map
  // greys and the speed chosen looks off.
  await press('#stats-button');
  await press('#pause');
  await wait(400);
  console.log('glance    :', await text('#stats-button'), '|', await text('#stats'));
  await shot('hud-1-stats-open-paused');
  // The speed already chosen, picked again, plays.
  await press(`input[name="speed"][value="${NORMAL}"]`);
  console.log('resumed   :', await evaluate(`document.querySelector('#pause').getAttribute('aria-pressed') === 'false'`));
  await press('#stats-button');

  // A phone held upright, with the Build tool in hand.
  await send('Emulation.setDeviceMetricsOverride', { width: 400, height: 780, deviceScaleFactor: 2, mobile: true });
  await wait(800);
  await key('b', 'KeyB');
  await wait(300);
  await shot('town-8');
  console.log('phone     :', await stripFits());
  await key('r', 'KeyR');
  await wait(300);
  await shot('town-9');
  const toolLines = await evaluate(`new Set([...document.querySelectorAll('#tools button')].filter((b) => b.getClientRects().length).map((b) => Math.round(b.getBoundingClientRect().top))).size`);
  console.log('phone     : tools on', toolLines, 'line(s)');
  expect(toolLines === 1, 'the phone tool bar is one line');
  // On a phone the list of where drivers lose time is with the rest of
  // the town's numbers, and the overlays are behind a button.
  console.log('phone     : lost time list', (await shown('#lost-time')) ? 'shown' : 'hidden');
  await press('#overlay-button');
  await wait(300);
  await shot('hud-2-phone-overlays');
  // The O key goes through the overlays and leaves them open.
  await key('o', 'KeyO');
  await wait(300);
  console.log('phone     : O key, overlays', (await shown('#overlay-choices')) ? 'open' : 'closed');
  await tap(`label:has(input[name="overlay"][value="congestion"])`);
  await wait(300);
  console.log('phone     : tapped, overlays', (await shown('#overlay-choices')) ? 'open' : 'closed', '| focus on the button:',
    await evaluate(`document.activeElement?.id === 'overlay-button'`), '|', await text('#overlay-key'));
  await shot('hud-3-phone-overlay-key');
  await press(`input[name="overlay"][value="none"]`);
  await press('#stats-button');
  await wait(300);
  console.log('phone     : with the numbers open, lost time list', (await shown('#lost-time')) ? 'shown' : 'hidden');
  await shot('hud-4-phone-stats-open');
  await evaluate(`document.querySelector('#lost-time button')?.click()`);
  await wait(600);
  await shot('lost-3-phone-camera-on-the-worst');
  const overflow = await evaluate(`[...document.querySelectorAll('#top > *, #dock > *, #overlays, #overlay-body, #stats, #inspector')].filter((e) => !e.hidden && e.getClientRects().length).map((e) => { const r = e.getBoundingClientRect(); return (r.left < 0 || r.right > innerWidth) ? e.id : null; }).filter(Boolean).join(',')`);
  console.log('phone     : off screen [' + overflow + ']');

  // Holding D or the right arrow moves the map, with the road tool in hand
  // too. The town is paused, so only the map moving changes the picture.
  await evaluate('document.activeElement?.blur()');
  await press('#pause');
  await key('r', 'KeyR');
  for (const [held, code] of [['d', 'KeyD'], ['ArrowRight', 'ArrowRight']]) {
    await wait(200);
    const before = await picture();
    await key(held, code, 0, 300);
    await wait(200);
    const moved = before !== (await picture());
    console.log('pan       :', held, moved ? 'moved the map' : 'did not move the map');
    expect(moved, `holding ${held} moves the map`);
  }
  await shot('pan-1-phone-after-keys');
  await press('#pause');

  // The day's card at midnight, with free build off again: how the day
  // went and what it paid. It stops nothing and takes no focus.
  await send('Emulation.clearDeviceMetricsOverride');
  await send('Emulation.setTouchEmulationEnabled', { enabled: false });
  await wait(500);
  await key('v', 'KeyV');
  await flipFreeBuild();
  // A card left from a day that paid nothing is put away first.
  if (await shown('#day-card')) await press('#day-card .close');
  const nextCard = async () => {
    await speed(8);
    for (let tries = 0; tries < 90 && !(await shown('#day-card')); tries++) await wait(500);
    await speed(NORMAL);
  };
  const beforePay = await budget();
  console.log('paying    :', await text('#glance-budget'));
  await evaluate('document.activeElement?.blur()');
  await nextCard();
  await wait(400);
  const card = await text('#day-card');
  const earned = Number(/earned \$([\d,]+)/.exec(card)?.[1].replaceAll(',', ''));
  console.log('day card  :', card, '|', beforePay, '->', await budget());
  expect(/Day \d+ is done/.test(card) && /\d+ of \d+ workers? got in on time|Nobody had a shift/.test(card), 'the card names the day and the share on time');
  expect(earned > 0 && (await budget()) === beforePay + earned, 'the budget rises by the money the card names');
  expect(!(await evaluate(`!!document.activeElement?.closest('#day-card')`)) && !(await isPaused()),
    'the card takes no focus and does not stop the game');
  console.log('worst     :', (await shown('#day-card .worst')) ? await text('#day-card .worst') : '(no junction lost time)');
  await shot('pay-5-day-card');
  await press('#stats-button');
  await wait(200);
  console.log('yesterday :', await text('#budget'));
  expect((await text('#budget')).includes(`Earned $${earned}.`), 'the numbers keep the last day');
  expect((await text('#budget')).includes('a day pays nothing'), 'the numbers say what free build does, after a day has ended');
  // In high contrast the knob of the switch is still drawn.
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] });
  const knob = await evaluate(`getComputedStyle(document.querySelector('#free-build'), '::after').backgroundImage`);
  await send('Emulation.setEmulatedMedia', { features: [] });
  console.log('knob      :', knob.slice(0, 40));
  expect(knob.includes('gradient'), 'the knob of the switch shows in high contrast');
  await shot('pay-6-numbers-after-a-day');
  await press('#stats-button');
  // On a phone: the budget, the card and the cost all inside the window.
  await send('Emulation.setDeviceMetricsOverride', { width: 400, height: 780, deviceScaleFactor: 2, mobile: true });
  await wait(600);
  await shot('pay-7-phone-day-card');
  const inside = (selector) => evaluate(`(() => { const r = document.querySelector('${selector}').getBoundingClientRect(); return r.width > 0 && r.left >= 0 && r.right <= innerWidth; })()`);
  expect((await inside('#stats-button')) && (await inside('#day-card')), 'the glance and the card fit a phone');
  await key('r', 'KeyR');
  await evaluate(`document.querySelector('input[name="road-mode"][value="road"]').click()`);
  /** Moves the pointer to a place in the window, and gives what the chips
   *  say then. */
  const point = async (x, y) => {
    await mouse('mouseMoved', { x, y }, { button: 'none' });
    return chips();
  };
  /** Clicks a place in the window. */
  const clickAt = async (x, y) => {
    await mouse('mouseMoved', { x, y }, { button: 'none' });
    await mouse('mousePressed', { x, y }, { buttons: 1 });
    await mouse('mouseReleased', { x, y });
  };
  // The cards and bars cover most of the map on a phone: the road goes
  // between places where the map shows, 20 m apart or more.
  const mapShows = await evaluate(`(() => {
    const places = [];
    for (let y = 10; y < innerHeight; y += 10)
      for (let x = 10; x < innerWidth; x += 10) if (document.elementFromPoint(x, y)?.localName === 'canvas') places.push([x, y]);
    return places;
  })()`);
  const [first] = mapShows;
  if (first) {
    await clickAt(...first);
    const far = mapShows.filter(([x, y]) => Math.hypot(x - first[0], y - first[1]) >= 20 * camera.zoom).slice(0, 10);
    for (const place of far) {
      if (costShown(await point(...place)) > 0) break;
    }
  }
  console.log('phone     :', mapShows.length, 'places show the map');
  console.log('phone     : cost', await chips(), '| chips inside', await inside('#note'));
  expect(costShown(await chips()) > 0 && (await inside('#note')), 'the cost shows on a phone, inside the window');
  await shot('pay-8-phone-cost');
  await key('Escape', 'Escape');
  await key('v', 'KeyV');
  // On a narrow phone a long line stops short of the close button.
  await send('Emulation.setDeviceMetricsOverride', { width: 320, height: 700, deviceScaleFactor: 2, mobile: true });
  await wait(400);
  const clear = await evaluate(`(() => {
    const line = document.querySelector('#day-card .went');
    line.textContent = '120 of 150 workers got in on time.';
    const range = document.createRange();
    range.selectNodeContents(line);
    const close = document.querySelector('#day-card .close').getBoundingClientRect();
    return [...range.getClientRects()].every((r) => r.right <= close.left || r.top >= close.bottom || r.bottom <= close.top);
  })()`);
  await shot('pay-9-narrow-phone-day-card');
  console.log('narrow    : the long line is clear of the close button', clear);
  expect(clear, 'on a narrow phone a long line of the card stops short of its close button');
  // A press on the card's junction, or on the card, puts the card away,
  // and the keys are the game's again.
  const junction = await shown('#day-card .worst');
  await tap(junction ? '#day-card .worst' : '#day-card');
  await wait(300);
  console.log('pressed   :', junction ? 'the worst junction' : 'the card', '|', (await shown('#day-card')) ? 'card stays' : 'card gone');
  expect(!(await shown('#day-card')), 'a press on the card or on its junction puts it away');
  await key(' ', 'Space');
  const spacePaused = await isPaused();
  expect(spacePaused, 'after the press the space bar pauses the game');
  if (spacePaused) await key(' ', 'Space');
  await send('Emulation.clearDeviceMetricsOverride');
  await wait(500);
  if (only !== 'quick') {
    // The card's time stands still while the game is paused. Left alone
    // with the game running, it goes after a while: 15 s, in `pay.ts`.
    await nextCard();
    await mouse('mouseMoved', middle, { button: 'none' });
    await press('#pause');
    await wait(16000);
    console.log('paused    :', (await shown('#day-card')) ? 'card stays' : 'card gone');
    expect(await shown('#day-card'), 'the card stays while the game is paused');
    await press('#pause');
    await wait(16000);
    console.log('left alone:', (await shown('#day-card')) ? 'card stays' : 'card gone');
    expect(!(await shown('#day-card')), 'the card goes by itself after a while');
    // A card held up by the pointer over it until the next midnight: the
    // new day's card takes its place.
    await nextCard();
    const first = await text('#day-title');
    await hover('#day-card');
    await speed(8);
    for (let tries = 0; tries < 120 && (await text('#day-title')) === first; tries++) await wait(500);
    await speed(NORMAL);
    console.log('next day  :', first, '->', await text('#day-title'));
    expect((await shown('#day-card')) && (await text('#day-title')) !== first, 'the next day takes the place of a card still up');
    await mouse('mouseMoved', middle, { button: 'none' });
    await press('#day-card .close');
  }
  // Free build belongs to the town. The hamlet is left with it on, and
  // with the money and the last day it has. The maps below are new
  // towns: each opens with free build off and the starting budget.
  const hamletMoney = await budget();
  await flipFreeBuild();
  const hamletDay = await text('#budget p');

  // Maps made up from a seed: the same seed gives the same map each time.
  // The last has a park west of the middle of the map.
  for (const seed of [1, 2, 3, 1541347068]) {
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/?seed=${seed}` }));
    expect((await text('#map-link')) === `Map ${seed}`, `the numbers name map ${seed}`);
    expect((await text('#clock')).startsWith('Day 1'), `map ${seed} runs`);
    expect((await budget()) === start && !(await shown('#day-card')), `map ${seed} is a new town: roads cost money, and it has ${start}`);
    await shot(`map-seed-${seed}`);
  }

  // The town is kept in the browser. A look at maps from links, as above,
  // leaves the town kept before as it was: the hamlet, with what was built
  // in it, opens at the plain address.
  const open = async (query = '') => {
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/${query}` }));
  };
  const stored = (name) => evaluate(`localStorage.getItem('roadwright.${name}')`);
  const keptMap = () => evaluate(`JSON.parse(localStorage.getItem('roadwright.town') ?? '{}').map ?? null`);
  /** Keeps the town now, as when the page is hidden, and gives how long it took, ms. */
  const keepNow = () => evaluate(`(() => { const from = performance.now(); window.dispatchEvent(new Event('pagehide')); return performance.now() - from; })()`);
  /** The clock of the game, in minutes since the start. */
  const minutes = async () => {
    const [, day, hours, mins] = ((await text('#clock')).match(/Day (\d+) ?(\d+):(\d+)/) ?? []).map(Number);
    return (day - 1) * 1440 + hours * 60 + mins;
  };
  const people = async () => parseInt(await text('#glance-people'));
  const keepNote = async () => ((await shown('#keep-note')) ? await text('#keep-note-text') : '(hidden)');
  await open();
  console.log('kept      :', await text('#map-link'), '|', await text('#clock'), '|', await text('#glance-people'));
  expect((await text('#map-link')) === 'The first hamlet', 'maps looked at from links leave the hamlet kept');
  expect((await minutes()) > 600, 'the hamlet that is kept is as old as it was');
  // Its switch is as it was left, and so are its money and its last day.
  // No card shows for a day that ended before the page was opened.
  console.log('kept pay  :', await text('#glance-budget'), '|', await text('#budget p'));
  expect((await text('#glance-budget')) === 'Free build', 'the kept town opens with free build on, as it was left');
  expect((await text('#budget p')) === hamletDay && !(await shown('#day-card')),
    'the kept town opens with its last day in the numbers, and with no card for it');
  await flipFreeBuild();
  expect((await budget()) === hamletMoney, 'the kept town has the money it had');

  // The window is one size in every Chrome from here on, so that the
  // places clicked are the same places on the map.
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 717, deviceScaleFactor: 1, mobile: false });
  const search = () => evaluate('location.search');
  const undoable = async () => (await evaluate(`document.querySelector('#undo').getAttribute('aria-disabled')`)) === 'false';
  /** Builds a road on the starting tile of a map not seen before, which
   *  a new map frames in the middle of the window. Returns whether one went
   *  up. */
  const buildRoad = async () => {
    await key('r', 'KeyR');
    let done = false;
    for (const [x, y] of [[450, 150], [680, 150], [450, 450], [680, 450], [560, 300]]) {
      await evaluate(`document.querySelector('#announce').textContent = ''`);
      await clickAt(x, y);
      await clickAt(x + 100, y);
      await key('Escape', 'Escape');
      done = (await announced()).startsWith('Road built');
      if (done) break;
    }
    await key('v', 'KeyV');
    return done;
  };
  /** What the bulldozer says it would remove at each of `places` on the screen. */
  const removed = async (places) => {
    await key('x', 'KeyX');
    const said = [];
    for (const place of places) said.push(await point(...place));
    await key('v', 'KeyV');
    await mouse('mouseMoved', { x: 640, y: 120 }, { button: 'none' });
    return said.join(' ');
  };
  /** Whether the game is asking before it keeps this town in place of the
   *  one in the browser, and a press with the mouse on one of its answers. */
  const asked = () => evaluate(`document.querySelector('#keep-instead').open`);
  const answer = (value) => tap(`#keep-instead button[value="${value}"]`);
  /** Whether the line about keeping the town has the button that keeps this
   *  town in place of the one in the browser. */
  const offered = () => shown('#keep-this');
  /** The page hidden and shown again, as when the player looks at another tab. */
  const hide = () => evaluate(`(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    delete document.hidden;
  })()`);
  /** Escape, with the number Chrome knows the key by: it closes a dialog. */
  const escape = async () => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  };
  /** A picture of the window at the size of a phone, then back to the size
   *  the places clicked are for. */
  const phoneShot = async (name) => {
    await send('Emulation.setDeviceMetricsOverride', { width: 400, height: 780, deviceScaleFactor: 2, mobile: true });
    await wait(500);
    await shot(name);
    await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 717, deviceScaleFactor: 1, mobile: false });
    await wait(500);
  };

  // A town from a link, while the browser keeps another, is never kept by
  // itself. It says so from the player's first change, and not before.
  await open('?seed=3');
  const hamlet = await stored('town');
  const hamletPeople = JSON.parse(hamlet).people;
  expect((await keepNote()) === '(hidden)', 'a map from a link that is only looked at says nothing');
  expect(await buildRoad(), 'a road goes up on map 3');
  console.log('not kept  :', await keepNote(), '| here', await people(), 'people | address', await search());
  // The kept town may have nobody yet, as this one: the note names its count all the same.
  expect((await keepNote()) === `This town is not kept. Your town of ${hamletPeople} people is.`,
    'a town from a link says from its first change that it is not kept, and which town is');
  expect((await offered()) && !(await shown('#keep-note-close')) && !(await shown('#keep-retry')),
    'the line has one button, to keep this town instead');
  expect((await search()) === '?seed=3', 'a town that is not kept stays at the address of its map');
  // It spends and is paid in its own game: the road took money, and the
  // first midnight pays. The line that it is not kept, the day's card and
  // the budget then all show under the clock, and none covers another.
  const spent = await budget();
  expect(spent < start, 'a road in a town that is not kept takes money from its budget');
  await nextCard();
  await wait(400);
  const paid = Number(/earned \$([\d,]+)/.exec(await text('#day-card'))?.[1].replaceAll(',', ''));
  console.log('not kept  : pays', spent, '->', await budget(), '|', await text('#day-card'));
  expect(paid > 0 && (await budget()) === spent + paid, 'a town that is not kept is paid at midnight');
  /** Whether each of the three is in the window, and clear of the other
   *  two and of the clock. */
  const apart = () => evaluate(`(() => {
    const boxes = ['#stats-button', '#keep-note', '#day-card', '#clock'].map((name) => document.querySelector(name).getBoundingClientRect());
    const clear = (a, b) => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
    return boxes.every((a, i) => a.width > 0 && a.left >= 0 && a.right <= innerWidth && boxes.every((b, j) => i >= j || clear(a, b)));
  })()`);
  await hover('#day-card');
  expect(await apart(), 'the budget, the line that the town is not kept and the day\'s card are each in the window, and none covers another');
  await shot('both-1-not-kept-day-card');
  await send('Emulation.setDeviceMetricsOverride', { width: 400, height: 780, deviceScaleFactor: 2, mobile: true });
  await wait(500);
  expect(await apart(), 'on a phone too the budget, the line and the card are each in the window, and none covers another');
  await shot('both-2-not-kept-day-card-phone');
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 717, deviceScaleFactor: 1, mobile: false });
  await wait(500);
  await mouse('mouseMoved', { x: 640, y: 400 }, { button: 'none' });
  await press('#day-card .close');
  await keepNow();
  expect((await stored('town')) === hamlet, 'a keep leaves the town in the browser as it was, to the letter');
  await hide();
  expect((await stored('town')) === hamlet, 'a hidden page leaves the town in the browser as it was');
  await reloads(() => send('Page.reload'));
  console.log('reloaded  :', await text('#map-link'), '|', await keepNote());
  expect((await stored('town')) === hamlet, 'the page loaded again leaves the town in the browser as it was');
  expect((await text('#map-link')) === 'Map 3' && !(await undoable()) && (await keepNote()) === '(hidden)',
    'the page loaded again starts the map from the link again');
  await open();
  expect((await text('#map-link')) === 'The first hamlet', 'the hamlet opens after a road was built on a map from a link');

  // A made-up map from a link, with a road and a building of the player's.
  await open('?seed=2');
  const hamletLeft = await stored('town');
  await key('r', 'KeyR');
  await clickAt(600, 250);
  await clickAt(720, 300);
  await key('Escape', 'Escape');
  console.log('keep road :', await announced());
  // A building beside the middle of the road, on one side or the other.
  await key('b', 'KeyB');
  let built = null;
  const across = [-50 / 130, 120 / 130];
  for (const away of [10, -10, 14, -14, 18]) {
    const [x, y] = [660 + across[0] * away, 275 + across[1] * away];
    const said = await point(x, y);
    if (said === '(hidden)' || said.startsWith('REFUSED')) continue;
    await clickAt(x, y);
    built = [x, y];
    console.log('keep build:', x, y, said, '|', await announced());
    break;
  }
  expect(built, 'a building goes up beside the new road');
  await key('v', 'KeyV');
  // The camera in on the new road: every place on the screen moves away
  // from there.
  const [pivot, wheel] = [[660, 275], -300];
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: pivot[0], y: pivot[1], deltaX: 0, deltaY: wheel });
  await wait(300);
  const places = [built ?? [0, 0], [710, 296]].map(([x, y]) =>
    [0, 1].map((axis) => pivot[axis] + ([x, y][axis] - pivot[axis]) * Math.exp(-wheel * 0.0015)));
  // The road took money. Free build is turned on, to see that the town
  // is kept with its switch and its money.
  const moneyLeft = await budget();
  expect(moneyLeft < start, 'the road on map 2 took money');
  await flipFreeBuild();
  const stands = await removed(places);
  await shot('keep-0-not-kept');

  // "Keep this one instead" asks first, and names the town in the browser.
  // Pressed with the mouse, as a player does. Nothing is written while it
  // asks, and no leaves all as it was.
  /** Whether all is as before the question: the town in the browser, the
   *  line with its button, the focus on the button, and the address. */
  const asBefore = async () =>
    !(await asked()) && (await stored('town')) === hamletLeft && (await offered()) &&
    (await evaluate('document.activeElement?.id')) === 'keep-this' && (await search()) === '?seed=2';
  await tap('#keep-this');
  console.log('asked     :', await asked(), '|', await text('#keep-instead'));
  expect((await asked()) && (await text('#keep-instead-lost')) === `Your town of ${JSON.parse(hamletLeft).people} people will be replaced.`,
    'the button asks first, and names the town that would be replaced');
  await shot('keep-3-asks-first');
  // The keys of the game are not for the map while it asks.
  await key('x', 'KeyX');
  expect((await toolInHand()) === 'look', 'the question keeps the keys to itself');
  await keepNow();
  await hide();
  expect((await stored('town')) === hamletLeft, 'nothing is written while the question is open');
  await answer('no');
  await wait(300);
  expect(await asBefore(), 'no changes nothing, in the browser or on the screen');
  await tap('#keep-this');
  await escape();
  await wait(300);
  expect(await asBefore(), 'Escape changes nothing');
  await tap('#keep-this');
  expect(await asked(), 'the button asks again');
  await clickAt(1100, 600);
  await wait(300);
  expect(await asBefore(), 'a click outside the question changes nothing');
  // A press that starts on an answer and ends outside the question is not
  // a click outside.
  await tap('#keep-this');
  const [noX, noY] = await centre('#keep-instead button[value="no"]');
  await mouse('mousePressed', { x: noX, y: noY }, { buttons: 1 });
  await mouse('mouseMoved', { x: 1100, y: 600 }, { button: 'left', buttons: 1 });
  await mouse('mouseReleased', { x: 1100, y: 600 });
  await wait(300);
  expect(await asked(), 'a press dragged from an answer to outside the question leaves it open');
  // A press outside that Escape cuts short is forgotten when the question
  // opens again: a click there with no press before it closes nothing.
  await mouse('mousePressed', { x: 1100, y: 600 }, { buttons: 1 });
  await escape();
  await mouse('mouseReleased', { x: 1100, y: 600 });
  await wait(300);
  expect(await asBefore(), 'Escape in the middle of a press outside changes nothing');
  await tap('#keep-this');
  await evaluate(`document.querySelector('#keep-instead').dispatchEvent(new MouseEvent('click', { clientX: 5, clientY: 5, bubbles: true }))`);
  expect(await asked(), 'a click outside with no press before it leaves the question open');
  // Yes: this town is written at once, and is the kept town from then on.
  await answer('yes');
  await wait(300);
  console.log('kept now  :', await keptMap(), '|', await keepNote(), '| address "' + (await search()) + '"');
  expect((await keptMap()) === 2 && (await keepNote()) === '(hidden)' && (await search()) === '',
    'yes keeps this town at once, takes the line away and makes the address the plain one');
  await reloads(() => send('Page.reload'));
  console.log('reloaded  :', await text('#map-link'), '|', await removed(places));
  expect((await text('#map-link')) === 'Map 2' && (await keepNote()) === '(hidden)', 'the town kept instead opens when the page is loaded again');
  expect(!stands.includes('(hidden)') && (await removed(places)) === stands, 'what was built is there after the page is loaded again');
  expect(!(await undoable()), 'nothing is left to undo');
  console.log('kept pay  :', await text('#glance-budget'), '|', `$${moneyLeft} before`);
  expect((await text('#glance-budget')) === 'Free build', 'the town kept instead has free build on, as it was when kept');
  await flipFreeBuild();
  expect((await text('#clock')).startsWith('Day 1') && (await budget()) === moneyLeft, 'the town kept instead has the money it had');

  // Some hours into its first day.
  await playFor(8, 5000);
  await press('#pause');
  const before = { removes: await removed(places), minutes: await minutes(), people: await people() };
  console.log('keep      :', before.removes, '|', await text('#clock'), '|', before.people, 'people');
  await shot('keep-1-before');
  const took = await keepNow();
  const town = await stored('town');
  console.log('keep took :', took.toFixed(2), 'ms for', town.length, 'letters');

  // The page closed and opened again at the plain address.
  await open();
  const after = { removes: await removed(places), minutes: await minutes(), people: await people() };
  console.log('opened    :', after.removes, '|', await text('#clock'), '|', after.people, 'people |', await text('#map-link'));
  await shot('keep-2-opened-again');
  expect((await text('#map-link')) === 'Map 2' && (await evaluate(`document.querySelector('#map-link').href`)).endsWith('?seed=2'),
    'a town opened again names its map and links to it');
  expect(!after.removes.includes('(hidden)') && after.removes === before.removes,
    'the road and the building are where they were on the screen');
  expect(after.minutes >= before.minutes && after.minutes <= before.minutes + 120, 'the clock goes on from where it was');
  expect(after.people === before.people, 'the people are all there');
  expect((await keepNote()) === '(hidden)', 'a town that opens says nothing about it');
  expect((await evaluate(`document.querySelector('#pause').getAttribute('aria-pressed')`)) === 'false', 'a town opened again runs');
  // Run for a short while, the town counts as opened: the mark that it was
  // being opened is gone, before the game next keeps the town.
  await until(`localStorage.getItem('roadwright.town.opening') === null`, 10000);
  expect((await stored('town.opening')) === null, 'a town that has run a while is no longer marked as being opened');

  // The links to maps leave at once, with no question: the town is kept as
  // the page goes, and is still in the browser on the other side.
  await tap('#stats-button');
  await reloads(() => tap('#new-map'));
  const fresh = await text('#map-link');
  console.log('new map   :', fresh, '|', await text('#clock'), '| address', await search(), '| kept', await keptMap());
  expect(fresh !== 'Map 2' && (await search()) === `?seed=${fresh.slice(4)}` && (await minutes()) < before.minutes,
    'the link to a new map leaves for it at once');
  expect((await keptMap()) === 2, 'the town is still in the browser after the link to a new map');
  await open();
  await tap('#stats-button');
  await reloads(() => tap('#map-link'));
  expect((await search()) === '?seed=2' && (await minutes()) < before.minutes, 'the link to play the map again leaves for it at once');
  expect((await keptMap()) === 2, 'the town is still in the browser after the link to play its map again');
  await open();
  expect((await text('#map-link')) === 'Map 2' && (await minutes()) >= before.minutes, 'the town opens again after both links');

  // Towns put in the browser by hand, from a map only looked at, which
  // keeps nothing of its own as the page goes. Then `query` is opened.
  const plant = async (kept, opening, query = '') => {
    await open('?seed=1');
    await evaluate(`localStorage.setItem('roadwright.town', ${JSON.stringify(kept)}); localStorage.${opening ? `setItem('roadwright.town.opening', '1')` : `removeItem('roadwright.town.opening')`}`);
    await open(query);
  };
  // A town kept with the camera far from any of it: it opens fitted to
  // the window, as one kept with no camera does. The places on the screen
  // where the bulldozer finds a road tell the two views apart.
  const roadsSeen = async () => {
    await key('x', 'KeyX');
    const seen = [];
    for (let y = 180; y <= 520; y += 40) {
      for (let x = 300; x <= 1000; x += 50) if ((await point(x, y)).includes('of road')) seen.push(`${x},${y}`);
    }
    await key('v', 'KeyV');
    return seen.join(' ');
  };
  const withCamera = (camera) => JSON.stringify({ ...JSON.parse(town), camera });
  await plant(withCamera(null), false);
  const fittedView = await roadsSeen();
  await plant(withCamera({ x: 1e6, y: -1e6, zoom: 2 }), false);
  const farView = await roadsSeen();
  console.log('far camera:', farView.split(' ').length, 'places on a road, fitted', fittedView.split(' ').length);
  expect((await text('#map-link')) === 'Map 2' && fittedView !== '' && farView === fittedView,
    'a camera kept far from the map opens fitted to the window');

  // A town that is kept but does not open: one letter of it changed. The
  // new map never takes its place by itself. Once something is built, the
  // line has the button that keeps the new map instead.
  const letter = town.length - 40;
  const damaged = town.slice(0, letter) + (town[letter] === 'A' ? 'B' : 'A') + town.slice(letter + 1);
  await plant(damaged, false);
  console.log('damaged   :', await keepNote(), '|', await text('#map-link'), '|', await text('#clock'));
  await shot('keep-4-could-not-open');
  expect((await keepNote()).startsWith('The saved town could not be opened'), 'a town that does not open is told of in a line');
  expect(!(await shown('#keep-retry')) && !(await offered()), 'a town that does not open has no button on its line while nothing is built');
  expect((await text('#map-link')) !== 'Map 2' && (await minutes()) < before.minutes, 'a town that does not open gives way to a new map');
  await tap('#keep-note-close');
  expect((await keepNote()) === '(hidden)', 'the line goes when its cross is pressed');
  expect(await buildRoad(), 'a road goes up on the new map');
  expect((await keepNote()) === 'The saved town could not be opened. This is a new map. It is not kept.' && (await offered()) && !(await shown('#keep-retry')),
    'the line is there again once something is built: it says the new map is not kept, with the button to keep it');
  await keepNow();
  await hide();
  expect((await stored('town')) === damaged, 'a town that does not open stays, whatever is built on the new map');
  await tap('#keep-this');
  expect((await text('#keep-instead-lost')) === `Your town of ${before.people} people will be replaced.`, 'the question names the town that does not open');
  await answer('yes');
  await wait(300);
  const replaced = await keptMap();
  await open();
  expect(replaced !== 2 && (await text('#map-link')) === `Map ${replaced}` && (await keepNote()) === '(hidden)',
    'the new map takes the place of the town that did not open when the player says so');
  // What is kept cannot be read at all: the question has no people to name.
  await plant('not a town', false);
  expect(await buildRoad(), 'a road goes up on the map that came for what could not be read');
  await tap('#keep-this');
  expect((await text('#keep-instead-lost')) === 'The saved town will be replaced.', 'the question names a town that cannot be read without its people');
  await answer('no');
  await wait(300);
  expect((await stored('town')) === 'not a town', 'no leaves what cannot be read as it was');

  // A town that was being opened when the game last stopped: it is taken
  // for one that crashed the game, and stays where it is. Try again opens it.
  await plant(town, true);
  console.log('crashed   :', await keepNote(), '|', await text('#map-link'));
  await shot('keep-5-did-not-open');
  expect((await keepNote()).startsWith('Your town did not open last time') && (await text('#map-link')) !== 'Map 2',
    'a town that crashed the game is not opened again');
  expect((await shown('#keep-retry')) && !(await offered()), 'its line has Try again alone while nothing is built');
  await keepNow();
  expect((await stored('town')) === town && (await stored('town.opening')) === '1',
    'a town that crashed the game stays, marked, while nothing is built on the new map');
  await reloads(() => tap('#keep-retry'));
  console.log('try again :', await text('#map-link'), '|', await keepNote(), '|', await removed(places));
  expect((await text('#map-link')) === 'Map 2' && (await keepNote()) === '(hidden)' && (await stored('town')) === town,
    'Try again opens the town that was taken for crashed');
  // Something built on the new map: a keep and a hidden page leave the
  // town and its mark alone, and Try again still opens the town.
  await plant(town, true);
  expect(await buildRoad(), 'a road goes up on the map that came after the crash');
  await keepNow();
  await hide();
  console.log('built on  :', await keepNote());
  await shot('keep-6-did-not-open-built');
  await phoneShot('keep-6-did-not-open-built-phone');
  expect((await stored('town')) === town && (await stored('town.opening')) === '1',
    'a town that crashed the game stays, marked, whatever is built on the new map');
  expect((await keepNote()) === 'Your town did not open last time. This is a new map. It is not kept.' && (await shown('#keep-retry')) && (await offered()),
    'its line says the new map is not kept, with both buttons, once something is built');
  await reloads(() => tap('#keep-retry'));
  expect((await text('#map-link')) === 'Map 2' && (await stored('town')) === town, 'Try again opens the town after something was built');
  // "Keep this one instead" on the new map: no leaves the town and its
  // mark, yes puts the new map in its place and takes the mark away.
  await plant(town, true);
  expect(await buildRoad(), 'a road goes up again on the map that came after the crash');
  await tap('#keep-this');
  await answer('no');
  await wait(300);
  expect((await stored('town')) === town && (await stored('town.opening')) === '1' && (await shown('#keep-retry')) && (await offered()),
    'no leaves the town that crashed, its mark and both buttons as they were');
  await tap('#keep-this');
  await answer('yes');
  await wait(300);
  expect((await stored('town.opening')) === null && (await keptMap()) !== 2 && (await keepNote()) === '(hidden)',
    'yes puts the new map in the place of the town that crashed and takes the mark away');

  // No room in the browser. What is kept is made small by hand first, so
  // that the town on the screen is sure to be the larger, whatever the map.
  const small = JSON.stringify({ map: 2, camera: null, people: 300, game: '' });
  const fill = () => evaluate(`(() => { let at = 0; for (const size of [65536, 1024, 16]) { try { for (;;) localStorage.setItem('fill' + at++, 'x'.repeat(size)); } catch {} } })()`);
  const unfill = () => evaluate(`Object.keys(localStorage).filter((name) => name.startsWith('fill')).forEach((name) => localStorage.removeItem(name))`);
  // The kept town, on map 2: the line says it is no longer kept.
  await plant(town, false);
  await evaluate(`localStorage.setItem('roadwright.town', ${JSON.stringify(small)})`);
  await fill();
  await keepNow();
  console.log('no room   :', await keepNote());
  expect((await keepNote()) === 'This town is too large to keep: what you build from now on will be gone when you come back.' && (await shown('#keep-note-close')),
    'a kept town that no longer fits says so');
  expect((await stored('town')) === small, 'a town that does not fit leaves what was kept as it was');
  await unfill();
  // A town from a link, on map 3, and yes to keeping it instead: the
  // line says that it did not fit, and the town in the browser stays.
  await plant(small, false, '?seed=3');
  expect(await buildRoad(), 'a road goes up on map 3 beside a town of 300 people');
  console.log('not kept  :', await keepNote());
  expect((await keepNote()) === 'This town is not kept. Your town of 300 people is.', 'the line names the 300 people of the town that is kept');
  await shot('keep-7-not-kept');
  await phoneShot('keep-7-not-kept-phone');
  await fill();
  await tap('#keep-this');
  expect((await text('#keep-instead-lost')) === 'Your town of 300 people will be replaced.', 'the question names the 300 people');
  await answer('yes');
  await wait(300);
  console.log('no room   :', await keepNote(), '| address', await search());
  await shot('keep-8-no-room');
  expect((await keepNote()) === 'This town could not be kept. Your town of 300 people is still kept.',
    'yes with no room says that the town was not kept, and which town is still kept');
  expect((await stored('town')) === small && (await offered()) && (await search()) === '?seed=3',
    'yes with no room leaves the town in the browser, the button and the address as they were');
  await unfill();
  await tap('#keep-this');
  await answer('yes');
  await wait(300);
  expect((await keptMap()) === 3 && (await keepNote()) === '(hidden)' && (await search()) === '', 'yes keeps the town once there is room');

  // A page that the browser brings back whole, as on Back, may hold a town
  // that another has since taken the place of. It opens the town that is
  // kept now, and does not write its own over it as it goes.
  const bringBack = () => evaluate(`window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true }))`);
  await evaluate(`localStorage.setItem('roadwright.town', ${JSON.stringify(hamlet)})`);
  await reloads(bringBack);
  console.log('back      :', await text('#map-link'), '|', await keepNote());
  expect((await stored('town')) === hamlet && (await text('#map-link')) === 'The first hamlet' && (await keepNote()) === '(hidden)',
    'a kept town brought back whole opens the town kept since, and leaves it as it was');
  // A town that is not kept writes over nothing: it stays as it was.
  await open('?seed=3');
  const keptBefore = await stored('town');
  expect(await buildRoad(), 'a road goes up on map 3 before the page is brought back');
  await bringBack();
  await wait(1000);
  expect((await undoable()) && (await offered()) && (await search()) === '?seed=3' && (await stored('town')) === keptBefore,
    'a town that is not kept, brought back whole, stays with what was built in it and leaves the kept town as it was');
  // A town of one is one person.
  await plant(JSON.stringify({ map: 2, camera: null, people: 1, game: '' }), false, '?seed=3');
  expect(await buildRoad(), 'a road goes up on map 3 beside a town of one');
  expect((await keepNote()) === 'This town is not kept. Your town of 1 person is.', 'the line names a town of one as 1 person');

  // With no town kept, a town from a link is the kept town from its first
  // change, though the change is taken back: the page loaded again opens it.
  await open('?seed=1');
  await evaluate(`localStorage.removeItem('roadwright.town'); localStorage.removeItem('roadwright.town.opening')`);
  await open('?seed=3');
  await keepNow();
  expect((await stored('town')) === null, 'with no town kept, a map from a link that is only looked at is not kept');
  expect(await buildRoad(), 'a road goes up on map 3 with no town kept');
  expect((await search()) === '' && (await keepNote()) === '(hidden)', 'with no town kept, the address is the plain one from the first change, and no line shows');
  await key('z', 'KeyZ', 2);
  expect(!(await undoable()), 'the road is taken back');
  await reloads(() => send('Page.reload'));
  console.log('no town   :', await text('#map-link'), '| address "' + (await search()) + '"');
  expect((await text('#map-link')) === 'Map 3' && (await search()) === '', 'with no town kept, a town from a link opens again after its only change is taken back');

  // The console: the key left of 1 opens it, keys typed in it are not the
  // game's, and its commands unlock everything, add money, turn
  // free build on and start a new town in place of the one kept.
  await open('?map=hamlet');
  await key('`', 'Backquote');
  expect(await shown('#dev-console'), 'the key left of 1 opens the console');
  expect((await command('help')).includes('unlock: Unlocks every road and building'), 'help lists the commands');
  await key('r', 'KeyR');
  expect((await toolInHand()) === 'look', 'keys typed in the console do not pick a tool');
  await evaluate(`document.querySelector('#dev-console input').value = ''`);
  expect((await command('unlock')) === 'Everything is unlocked.', 'unlock says what it did');
  expect((await text('#milestone')).includes('Everything is unlocked'), 'unlock reaches every milestone');
  const budgetBefore = await budget();
  expect((await command('budget 1000')).startsWith('The crew has'), 'budget says what the crew has');
  expect((await budget()) === budgetBefore + 1000, 'budget adds money');
  await command('free on');
  expect((await text('#glance-budget')) === 'Free build', 'free on turns free build on');
  expect((await command('budget lots')).startsWith('Say how many dollars'), 'a command typed wrong says why');
  await shot('console');
  await key('`', 'Backquote');
  expect(!(await shown('#dev-console')), 'the key left of 1 closes the console');
  expect(await buildRoad(), 'a road goes up on the hamlet');
  await keepNow();
  expect((await stored('town')) !== null, 'the hamlet is kept');
  await key('`', 'Backquote');
  await reloads(() => command('restart 3'));
  expect((await search()) === '?seed=3' && (await stored('town')) === null && (await text('#map-link')) === 'Map 3',
    'restart 3 forgets the town kept and starts one on map 3');
  await key('`', 'Backquote');
  expect(await shown('#dev-console'), 'the console opens again');
  await key('Escape', 'Escape');
  expect(!(await shown('#dev-console')), 'Escape closes the console');

  // Letters from residents, in towns of their own: they take days of play,
  // so a quick run leaves them out.
  if (only !== 'quick') await letters();
  await shortRoads();
  await brush();
  tellProblems();
} finally {
  chrome.kill();
}
