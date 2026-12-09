// The part of the browser check that looks at the letters from residents:
// a pin on the map for each, the count in the town at a glance, the letter
// picked with its writer's way to work, and the thank-you. It opens towns
// that `letter-towns.mjs` makes, each a little short of its news.
import { letterTowns } from './letter-towns.mjs';

const DESK = { name: 'desk', width: 1280, height: 717, deviceScaleFactor: 1, mobile: false };
const PHONE = { name: 'phone', width: 400, height: 780, deviceScaleFactor: 2, mobile: true };
const NARROW = { name: 'narrow', width: 320, height: 700, deviceScaleFactor: 2, mobile: true };

/** Checks the letters, with the helpers of the browser check. */
export async function checkLetters({ send, evaluate, expect, shot, text, shown, key, tap, mouse, rightDrag, chips, speed, NORMAL, budget, toolInHand, wait, until, playFor, reloads, port }) {
  const towns = await letterTowns();
  // The start of the letter: who, where to and how slow. How many share
  // the road is counted afresh each time it is told.
  const letter = towns.said.split(' as long')[0];
  const writer = letter.split(':')[0];

  const size = async ({ name, ...metrics }) => {
    await send('Emulation.setDeviceMetricsOverride', metrics);
    await wait(500);
  };
  /** Opens a town put in the browser by hand, from a map only looked at,
   *  which keeps nothing of its own as the page goes. Everything the game
   *  reads out from then on is in `said`, and `jumps` counts the times the
   *  count of letters jumps. */
  const listen = () => evaluate(`(() => {
    // The card of the City Level and the tray of buildings left to place
    // stand over the middle of a phone, where the camera puts a pin, and
    // neither can be put away. These checks are about the letters, so both
    // are hidden here.
    document.head.append(Object.assign(document.createElement('style'), { textContent: '#mission-card, #deck-tray { display: none !important }' }));
    window.said = [];
    const announcer = document.querySelector('#announce');
    new MutationObserver(() => window.said.push(announcer.textContent)).observe(announcer, { childList: true, characterData: true, subtree: true });
    window.jumps = 0;
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...how) {
      if (this.id === 'letters-button') window.jumps += 1;
      return animate.apply(this, how);
    };
  })()`);
  const open = async (town) => {
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/?seed=1` }));
    await evaluate(`localStorage.clear(); localStorage.setItem('roadwright-muted', '1'); localStorage.setItem('roadwright.town', ${JSON.stringify(town)})`);
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/` }));
    await listen();
  };
  /** Keeps the town as when the page is hidden, and loads the page again. */
  const loadAgain = async () => {
    await evaluate(`window.dispatchEvent(new Event('pagehide'))`);
    await reloads(() => send('Page.reload'));
    await listen();
  };
  const pause = async (on) => {
    if ((await evaluate(`document.querySelector('#pause').getAttribute('aria-pressed') === 'true'`)) !== on) {
      await evaluate(`document.querySelector('#pause').click()`);
    }
    await wait(300);
  };
  /** Plays on at 8× until `holds`, then stops the clock. */
  const playUntil = async (holds) => {
    await pause(false);
    await speed(8);
    const came = await until(holds);
    await speed(NORMAL);
    return came;
  };
  const pins = () => evaluate(`[...document.querySelectorAll('.letter-pin')].map((pin) => pin.ariaLabel)`);
  const thanks = () => evaluate(`[...document.querySelectorAll('.letter-thanks')].map((mark) => mark.ariaLabel)`);
  const count = async () => ((await shown('#letters-button')) ? await text('#letters-button') : '(hidden)');
  /** How many times a line was read out, alone or with other news. */
  const told = (line) => evaluate(`window.said.filter((said) => said.includes(${JSON.stringify(line)})).length`);
  /** What has the keyboard: its id, or its class. */
  const focus = () => evaluate(`document.activeElement.id || document.activeElement.className || document.activeElement.localName`);
  /** Where an element is in the window, or null if it does not show. */
  const box = (selector, nth = 0) => evaluate(`(() => {
    const found = document.querySelectorAll('${selector}')[${nth}];
    if (!found || found.getClientRects().length === 0) return null;
    const { left, top, right, bottom } = found.getBoundingClientRect();
    return { left, top, right, bottom, x: (left + right) / 2, y: (top + bottom) / 2 };
  })()`);
  const point = (place) => mouse('mouseMoved', place, { button: 'none' });
  /** The first place up the window from \`place\` where the map shows,
   *  or a pin over it, and the map \`height\` pixels above it too. The
   *  tools that build put bars over the map, more of it on a phone. */
  const openMap = async ({ x, y }, height = 0) => {
    const found = await evaluate(`(() => {
      const onMap = (y) => document.elementsFromPoint(${x}, y).find((found) => !found.closest('.letter-pin'))?.localName === 'canvas';
      const clear = (y) => {
        for (let up = 0; up <= ${height}; up += 8) if (!onMap(y - up)) return false;
        return true;
      };
      for (let y = ${y}; y > 0; y -= 10) if (clear(y)) return y;
      return null;
    })()`);
    if (found === null) throw new Error(`no map shows above ${x}, ${y}`);
    return { x, y: found };
  };
  /** Moves the map, if need be, so that the first pin is clear of the
   *  controls. */
  const bringOut = async () => {
    const pin = await box('.letter-pin');
    const from = { x: pin.x, y: pin.bottom };
    const to = await openMap(from, pin.bottom - pin.top);
    if (to.y === from.y) return;
    // The drag starts on the open map, as a right press on a pin moves
    // nothing, and goes as far up as the pin has to.
    await rightDrag(to, { x: to.x, y: 2 * to.y - from.y });
    await wait(300);
  };
  const click = async (place) => {
    await point(place);
    await mouse('mousePressed', place, { buttons: 1 });
    await mouse('mouseReleased', place);
    await wait(300);
  };
  const escape = async () => {
    await key('Escape', 'Escape');
    await wait(200);
  };
  /** The Tab key: on to the next thing that takes the keyboard. */
  const tab = async () => {
    for (const type of ['keyDown', 'keyUp']) {
      await send('Input.dispatchKeyEvent', { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    }
    await wait(300);
  };
  /** A key that presses the button the keyboard is on. */
  const pressKey = async (key, text, windowsVirtualKeyCode) => {
    const code = key === ' ' ? 'Space' : key;
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, text, windowsVirtualKeyCode });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode });
    await wait(500);
  };
  const enter = () => pressKey('Enter', '\r', 13);
  const space = () => pressKey(' ', ' ', 32);
  /** A finger on a place in the window. */
  const fingerAt = async ({ x, y }) => {
    await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 0 }] });
    await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    await wait(500);
  };
  /** A finger on the middle of an element. */
  const finger = async (selector) => fingerAt(await box(selector));
  /** A press on the map with the main button that leaves the keyboard
   *  where it is, as no press of a real mouse does. It stands for what
   *  takes a letter away while the keyboard is on its pin. */
  const pressQuietly = ({ x, y }) => evaluate(`(() => {
    const canvas = document.querySelector('canvas');
    for (const [type, buttons] of [['pointerdown', 1], ['pointerup', 0]]) {
      canvas.dispatchEvent(new PointerEvent(type, { pointerId: 1, pointerType: 'mouse', clientX: ${x}, clientY: ${y}, button: 0, buttons, bubbles: true }));
    }
  })()`);
  /** The words of what an answer paid, over its heart, or '' with none. */
  const paidTag = () => evaluate(`document.querySelector('.letter-thanks .paid')?.textContent ?? ''`);
  const PAID = `+$${towns.pays.toLocaleString('en-US')}`;
  const PAID_SAID = `${towns.thanked} $${towns.pays.toLocaleString('en-US')} paid.`;
  /** Which letter is picked, by its place among the pins, or -1. */
  const picked = () => evaluate(`[...document.querySelectorAll('.letter-pin')].findIndex((pin) => pin.getAttribute('aria-pressed') === 'true')`);
  /** Whether the inspector tells of the writer of a letter, with their
   *  way to work drawn on the map. */
  const tellsOf = async (name) => (await shown('#inspector')) && (await text('#inspector-name')).startsWith(name) && (await shown('#inspector-way'));
  /** Whether everything in `these` that shows is in the window, clear of
   *  everything else in `these` and of each of `those`. */
  const apart = (these, those = []) => evaluate(`(() => {
    const boxes = (names) => names.flatMap((name) => [...document.querySelectorAll(name)]).filter((found) => found.getClientRects().length > 0).map((found) => found.getBoundingClientRect());
    const [these, those] = [boxes(${JSON.stringify(these)}), boxes(${JSON.stringify(those)})];
    const clear = (a, b) => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
    const inside = (a) => a.left >= 0 && a.top >= 0 && a.right <= innerWidth && a.bottom <= innerHeight;
    return these.every((a, i) => inside(a) && those.every((b) => clear(a, b)) && these.every((b, j) => i >= j || clear(a, b)));
  })()`);
  /** The controls that a pin, a thank-you and the note by them must not
   *  be under where they are meant to be seen. */
  const CONTROLS = ['#top .card', '#dock .card'];
  /** Whether the tip of a pin is in the middle of the window, where the
   *  camera puts the place it moves to. */
  const centred = async (nth) => {
    const pin = await box('.letter-pin', nth);
    return pin !== null && Math.abs(pin.x - (await evaluate('innerWidth')) / 2) <= 2;
  };
  /** Whether the thank-you is gone. Until then, keeps in `faintest` the
   *  least it has shown of itself, from 1 down to 0. */
  const FADED = `(() => { const mark = document.querySelector('.letter-thanks'); if (mark) window.faintest = Math.min(window.faintest ?? 1, Number(getComputedStyle(mark).opacity)); return !mark; })()`;
  /** Slides the map away, so that a pin is not where it was. */
  const slide = async () => {
    await key('d', 'KeyD', 0, 500);
    await wait(200);
  };

  // A letter comes, and all there is to do with it.
  for (const view of [DESK, PHONE]) {
    const { name } = view;
    await size(view);
    await open(towns.before);
    console.log(`letters ${name}: before`, await text('#clock'), '|', await pins(), '|', await count());
    expect((await pins()).length === 0 && (await count()) === '(hidden)', `${name}: no pin and no count while there is no letter`);
    await shot(`letters-1-none-${name}`);

    const came = await playUntil(`document.querySelector('#letters-button').getClientRects().length > 0`);
    await pause(true);
    console.log(`letters ${name}: came`, came, await text('#clock'), '|', await pins(), '|', await count(), '| told', await told(letter), '| jumps', await evaluate('window.jumps'));
    expect(came && (await pins()).length === 1 && (await pins())[0].startsWith(letter), `${name}: a letter comes with one pin, which says it`);
    expect((await count()) === '1 letter', `${name}: the glance says "1 letter"`);
    expect((await told(letter)) === 1, `${name}: the letter is read out once`);
    expect((await evaluate('window.jumps')) === 1, `${name}: the count jumps once`);
    // Half a day on it is still there, and nothing more was said of it.
    await pause(false);
    await playFor(8, 4000);
    await pause(true);
    expect((await pins()).length === 1 && (await told(writer)) === 1, `${name}: a letter that stays is not told again`);
    expect(await apart(['#letters-button', '#stats-button', '#time', '#overlays', '#town-warning']), `${name}: the count is in the window and covers nothing`);
    expect(await apart(['.letter-pin']), `${name}: the pin is in the window`);
    await shot(`letters-2-pin-${name}`);

    // The pointer over the pin, and the keyboard on it: its line, in the
    // note, and nothing else.
    const line = (await pins())[0];
    const pin = await box('.letter-pin');
    await point(pin);
    await wait(200);
    console.log(`letters ${name}: hover`, await chips(), '| inspector', await shown('#inspector'));
    expect((await chips()) === `[${line}]` && !(await shown('#inspector')), `${name}: the pointer over a pin shows its line and opens nothing`);
    expect(await apart(['#note']), `${name}: the line is in the window`);
    await shot(`letters-3-line-${name}`);
    await point({ x: pin.x, y: pin.y + 120 });
    await wait(200);
    expect((await chips()) === '(hidden)', `${name}: the line goes when the pointer leaves the pin`);
    await tab();
    const focused = await evaluate(`document.activeElement.className + (document.activeElement.matches(':focus-visible') ? ' ringed' : '')`);
    console.log(`letters ${name}: focus`, focused, '|', await chips());
    expect(focused === 'letter-pin ringed' && (await chips()) === `[${line}]`, `${name}: the keyboard on a pin shows its line`);
    expect(!(await shown('#inspector')) && (await evaluate(`document.querySelector('dialog[open]') === null`)), `${name}: the line takes no focus and opens nothing`);
    await shot(`letters-3-line-by-keyboard-${name}`);
    await enter();
    expect((await tellsOf(writer)) && (await picked()) === 0, `${name}: Enter on a pin picks its letter`);
    expect((await chips()) === '(hidden)', `${name}: the line of a letter picked from the keyboard goes: the inspector says it`);
    await escape();
    expect((await focus()) === 'letter-pin' && (await chips()) === `[${line}]` && !(await shown('#inspector')), `${name}: Escape puts the letter away, and the pin that the keyboard is on says its line again`);
    await space();
    console.log(`letters ${name}: space on a pin`, await picked(), '| note', await chips());
    expect((await tellsOf(writer)) && (await picked()) === 0 && (await chips()) === '(hidden)', `${name}: the space bar on a pin picks its letter, and its line goes from the note`);
    await escape();
    // With a tool that builds in hand and the pointer over the map, the
    // keyboard that comes to a pin still shows its line. The pointer takes
    // the note back when it moves over the map, so that the player sees
    // what a press would do. And the line goes with the pin as the keys
    // move the map: up the window, where a note as wide as a phone has
    // room to follow.
    await key('r', 'KeyR');
    const aside = await openMap({ x: view.width - 30, y: view.height - 190 });
    await point(aside);
    await wait(200);
    const withTool = await chips();
    // The keyboard leaves the pin and comes back to it, the pointer still.
    await evaluate(`(() => { const pin = document.querySelector('.letter-pin'); pin.blur(); pin.focus(); })()`);
    await wait(200);
    const noteAt = async () => ({ note: (await box('#note'))?.y, pin: (await box('.letter-pin')).y });
    console.log(`letters ${name}: focus with the road tool`, await toolInHand(), '| before', withTool, '| now', await chips());
    expect((await toolInHand()) === 'road' && withTool !== `[${line}]` && (await chips()) === `[${line}]`, `${name}: with the road tool in hand and the pointer over the map, the keyboard that comes to a pin shows its line`);
    await point({ x: aside.x - 2, y: aside.y });
    await wait(200);
    // What the tool says depends on the roads near the pointer, which a
    // phone shows more of: it is enough that the line of the letter goes.
    const toolSays = await chips();
    console.log(`letters ${name}: the pointer moves with the road tool`, await focus(), '|', toolSays);
    expect((await focus()) === 'letter-pin' && toolSays !== `[${line}]` && toolSays !== '(hidden)', `${name}: the pointer that moves over the map takes the note back for the tool in hand, with the keyboard still on the pin`);
    await point({ x: -5, y: -5 });
    await wait(200);
    const stood = await noteAt();
    await key('s', 'KeyS', 0, 120);
    await wait(200);
    const went = await noteAt();
    console.log(`letters ${name}: the keys move the map`, stood, '->', went);
    expect(went.pin < stood.pin - 20 && Math.abs(went.note - stood.note - (went.pin - stood.pin)) <= 2, `${name}: the line follows a pin in focus as the keys move the map`);
    await key('w', 'KeyW', 0, 120);
    await key('v', 'KeyV');
    await evaluate('document.activeElement.blur()');
    await wait(200);
    expect((await chips()) === '(hidden)' && !(await shown('#inspector')), `${name}: Escape puts the letter away, and the line goes with the focus`);

    // A press on the pin picks the letter. Where the inspector comes up
    // over the pin, as on a phone, the camera brings the pin out from
    // under it: so the pin is looked for again before each press.
    await click(await box('.letter-pin'));
    await point({ x: view.width - 30, y: view.height - 190 });
    console.log(`letters ${name}: picked`, await text('#inspector-name'), '|', await text('#inspector-text'), '|', await text('#inspector-key'));
    expect((await tellsOf(writer)) && (await picked()) === 0, `${name}: a press on a pin picks the letter: the inspector names the writer and their way is drawn`);
    expect((await text('#inspector-text')).includes(`0 of ${towns.drives} quick drives`), `${name}: the inspector says how far the letter is from an answer`);
    expect(await apart(['#inspector'], ['#dock .card', '#time', '#stats-button', '#letters-button']), `${name}: the inspector is in the window and covers no control`);
    expect(await apart(['.letter-pin'], CONTROLS), `${name}: the pin of the letter picked is clear of the controls`);
    await shot(`letters-4-picked-${name}`);
    await escape();
    expect(!(await shown('#inspector')) && (await picked()) === -1, `${name}: Escape puts the letter away`);
    // A press elsewhere puts it away too, as for anyone the inspector shows.
    await click(await box('.letter-pin'));
    expect((await picked()) === 0, `${name}: the letter is picked again`);
    await click({ x: view.width - 30, y: view.height - 190 });
    expect((await picked()) === -1 && !(await shown('#inspector-way')), `${name}: a press elsewhere puts the letter away`);
    await escape();

    // A drag that starts on a pin moves the map, and picks nothing.
    const from = await box('.letter-pin');
    await point(from);
    await mouse('mousePressed', from, { buttons: 1 });
    for (const far of [20, 40]) await mouse('mouseMoved', { x: from.x - far, y: from.y - far }, { buttons: 1 });
    await mouse('mouseReleased', { x: from.x - 40, y: from.y - 40 });
    await wait(300);
    // The pointer is on the pin still, which is a little bigger for it:
    // its tip is where it was on the map.
    const to = await box('.letter-pin');
    console.log(`letters ${name}: drag from a pin`, Math.round(from.x), Math.round(from.bottom), '->', Math.round(to.x), Math.round(to.bottom));
    expect(Math.abs(to.x - from.x + 40) <= 1 && Math.abs(to.bottom - from.bottom + 40) <= 1 && (await picked()) === -1 && !(await shown('#inspector')),
      `${name}: a drag that starts on a pin moves the map and picks nothing`);

    // A tool that builds takes no notice of a pin: the press is its own.
    await key('r', 'KeyR');
    await wait(300);
    await bringOut();
    await click(await box('.letter-pin'));
    console.log(`letters ${name}: road tool on a pin`, await text('#help'), '| inspector', await shown('#inspector'));
    expect((await text('#help')).startsWith('Click to build this piece') && !(await shown('#inspector')), `${name}: with the road tool, a press on a pin starts a road`);
    await escape();
    await escape();

    // The count goes to the pin and picks the letter: by mouse, by
    // keyboard and by a finger.
    for (const [how, pressIt] of [
      ['mouse', () => tap('#letters-button')],
      ['keyboard', async () => {
        await evaluate(`document.querySelector('#letters-button').focus()`);
        await enter();
      }],
      ['finger', () => finger('#letters-button')],
    ]) {
      await slide();
      const before = await box('.letter-pin');
      await pressIt();
      await wait(500);
      console.log(`letters ${name}: count by ${how}`, before && Math.round(before.x), '->', Math.round((await box('.letter-pin'))?.x), '|', await text('#inspector-name'));
      expect((await tellsOf(writer)) && (await picked()) === 0 && (await centred(0)), `${name}: the count pressed by ${how} goes to the pin and picks the letter`);
      expect(await apart(['.letter-pin'], CONTROLS), `${name}: the pin that the count goes to is clear of the controls`);
      if (how === 'mouse') await shot(`letters-5-count-${name}`);
      await escape();
      expect(!(await shown('#inspector')) && (await picked()) === -1, `${name}: Escape puts away the letter that the count picked`);
    }

    // The count pressed while the town's numbers are open, and on a phone
    // the list of overlays: both close, and leave the room to the letter.
    await evaluate(`document.querySelector('#stats-button').click(); document.querySelector('#overlay-button').click()`);
    await wait(200);
    const wereOpen = (await shown('#stats')) && (await evaluate(`document.querySelector('#overlays').hasAttribute('data-open')`));
    await evaluate(`document.querySelector('#letters-button').focus()`);
    await enter();
    console.log(`letters ${name}: count with the numbers open`, wereOpen, '| numbers', await shown('#stats'), '| overlays', await evaluate(`document.querySelector('#overlays').hasAttribute('data-open')`));
    expect(wereOpen && !(await shown('#stats')) && !(await evaluate(`document.querySelector('#overlays').hasAttribute('data-open')`)) && (await tellsOf(writer)),
      `${name}: the count pressed with the town's numbers and the overlays open closes both and picks the letter`);
    expect(await apart(['#inspector'], ['#dock .card', '#time', '#stats-button', '#letters-button']), `${name}: the inspector that comes up then covers no control`);
    await escape();

    // The page loaded again: the same pin, and not a word.
    await loadAgain();
    await pause(true);
    console.log(`letters ${name}: loaded again`, await pins(), '|', await count(), '| said', await evaluate('window.said'));
    expect((await pins()).length === 1 && (await pins())[0].startsWith(letter) && (await count()) === '1 letter', `${name}: a save and a load show the same pin and count`);
    expect((await told(writer)) === 0 && (await evaluate('window.jumps')) === 0, `${name}: a letter that was there before the page is not told again`);
    await shot(`letters-6-loaded-again-${name}`);

    // As far out and as close in as the map goes, about the tip of the
    // pin: the pin is the same size and still in the window. Close in,
    // the tip may be some pixels from where it was: it stands on a whole
    // pixel, and what it was off by far out is 200 times as much here.
    const tip = async () => {
      const pin = await box('.letter-pin');
      return { x: pin.x, y: pin.bottom - 2, wide: pin.right - pin.left };
    };
    const before = await tip();
    for (const [zoomed, deltaY] of [['far-out', 6000], ['close-in', -9000]]) {
      await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: before.x, y: before.y, deltaX: 0, deltaY });
      await wait(500);
      const now = await tip();
      console.log(`letters ${name}: zoomed ${zoomed}`, before, '->', now);
      const slack = deltaY > 0 ? 1 : 100;
      expect(now.wide === before.wide && Math.abs(now.x - before.x) <= slack && Math.abs(now.y - before.y) <= slack && (await apart(['.letter-pin'])),
        `${name}: zoomed ${zoomed}, the pin is the same size on the same place`);
      await shot(`letters-6-zoomed-${zoomed}-${name}`);
    }
  }

  // As many letters as can be open: the count goes round them in turn.
  for (const view of [DESK, PHONE]) {
    const { name } = view;
    await size(view);
    await open(towns.full);
    await pause(true);
    const lines = await pins();
    console.log(`letters ${name}: full`, lines, '|', await count());
    expect(lines.length === towns.most && (await count()) === `${towns.most} letters` && (await told('')) === 0, `${name}: a town with as many letters as can be open shows a pin for each and counts them, untold`);
    await shot(`letters-7-three-${name}`);
    for (const turn of [...lines.keys(), 0]) {
      await tap('#letters-button');
      await wait(500);
      const who = lines[turn].split(':')[0];
      expect((await picked()) === turn && (await tellsOf(who)) && (await centred(turn)), `${name}: press ${turn + 1} of the count goes to letter ${turn + 1} in turn`);
      expect(await apart(['#inspector'], ['#dock .card', '#time', '#stats-button', '#letters-button']), `${name}: the inspector of letter ${turn + 1} covers no control`);
      if (turn !== 1) continue;
      await shot(`letters-7-three-second-${name}`);
      if (view !== DESK) continue;
      // The way under the traffic overlay, and the overlay off again.
      await key('o', 'KeyO');
      await wait(800);
      await shot('letters-7-three-traffic-desk');
      for (let more = 0; more < 3; more++) await key('o', 'KeyO');
    }
    await escape();

    // With the junction tool, a press on a pin is the tool's.
    await key('j', 'KeyJ');
    await click(await box('.letter-pin'));
    console.log(`letters ${name}: junction tool on a pin`, await toolInHand(), '| inspector', await shown('#inspector'), '| picked', await picked());
    expect((await toolInHand()) === 'junction' && !(await shown('#inspector')) && (await picked()) === -1, `${name}: with the junction tool, a press on a pin picks no letter`);
    await key('v', 'KeyV');

    // A letter that goes while the keyboard is on its pin: its writer's
    // home comes down. The count has moved the camera to the pin, three
    // pixels to the metre, which tells where the home is on the screen.
    // The keyboard goes to the count, and the line goes from the note.
    await evaluate(`document.querySelector('.letter-pin').focus()`);
    await wait(300);
    const first = await box('.letter-pin');
    const firstHome = { x: first.x + 3 * (towns.fullHome[0] - towns.fullPin[0]), y: first.bottom - 2 + 3 * (towns.fullHome[1] - towns.fullPin[1]) };
    const shownFirst = (await focus()) === 'letter-pin' && (await chips()) === `[${lines[0]}]`;
    await key('x', 'KeyX');
    await pressQuietly(firstHome);
    await wait(500);
    console.log(`letters ${name}: gone in focus`, shownFirst, '| pins', (await pins()).length, '|', await count(), '| focus', await focus(), '| note', await chips());
    expect(shownFirst && (await pins()).length === lines.length - 1, `${name}: the letter of a home that comes down goes while the keyboard is on its pin`);
    expect((await focus()) === 'letters-button', `${name}: the keyboard goes from a pin that is gone to the count`);
    expect((await chips()) === '(hidden)', `${name}: the line of a pin that is gone goes from the note`);

    // With the bulldozer, a press on a pin is the tool's: what is under
    // the tip of the pin goes, and no letter is picked. The count first
    // brings the pin to the middle of the window, clear of the dock, and
    // Escape puts its letter away.
    await tap('#letters-button');
    await wait(500);
    await escape();
    if ((await toolInHand()) !== 'bulldoze') await key('x', 'KeyX');
    const doomed = await box('.letter-pin');
    await click({ x: doomed.x, y: doomed.bottom - 4 });
    const removed = (await evaluate('window.said')).at(-1);
    console.log(`letters ${name}: bulldozer on a pin`, removed, '| inspector', await shown('#inspector'));
    expect((await toolInHand()) === 'bulldoze' && /removed$/.test(removed) && !(await shown('#inspector')), `${name}: with the bulldozer, a press on a pin takes away what is under it and picks no letter`);
    await key('v', 'KeyV');
  }

  // Everything that can stand under the glance, at once: the count, the
  // line about growth, the line about a town that is not kept and the
  // day's card, in the longest words the game has for each. The game
  // puts away the two that it has no cause to show, so the page is told
  // to show them all the same.
  await evaluate(`(() => {
    document.head.append(Object.assign(document.createElement('style'), { textContent: '#town-warning[hidden] { display: block !important } #day-card[hidden] { display: grid !important }' }));
    const show = (name, words) => { const found = document.querySelector(name); found.hidden = false; if (words) found.textContent = words; };
    show('#town-warning', 'Not growing: build a place of work');
    show('#keep-note');
    show('#keep-note-text', 'Your town did not open last time. This is a new map. It is not kept.');
    show('#keep-retry');
    show('#keep-this');
    document.querySelector('#keep-note-close').hidden = true;
    show('#day-card');
    show('#day-title', 'Day 12 is done');
    show('#day-card .went', '148 of 161 workers got in on time.');
    show('#day-card .went + p', 'The crew earned $1,148. $400 of that comes with every day.');
    show('#day-card .worst', 'Worst junction: 12 cars held up');
  })()`);
  const UNDER = ['#stats-button', '#letters-button', '#town-warning', '#keep-note', '#day-card'];
  for (const view of [DESK, PHONE, NARROW]) {
    await size(view);
    const fits = await apart(UNDER, ['#time', '#overlays', '#dock .card']);
    console.log(`letters ${view.name}: all under the glance`, fits);
    expect(fits, `${view.name}: the glance, the count and all that stands under them are in the window and none covers another`);
    await shot(`letters-8-glance-full-${view.name}`);
  }

  // A letter answered: the pin goes, the crew is paid, and a thank-you
  // stands at the writer's home for a day.
  for (const view of [DESK, PHONE]) {
    const { name } = view;
    await size(view);
    await open(towns.nearly);
    await pause(true);
    await tap('#letters-button');
    await wait(500);
    console.log(`thanks ${name}: nearly`, await text('#inspector-text'));
    expect((await text('#inspector-text')).includes(`${towns.quick} of ${towns.drives} quick drives`) && (await text('#inspector-text')).includes(`and pay $${towns.pays.toLocaleString('en-US')}`),
      `${name}: a letter near its answer says how near, and what the answer pays`);
    await shot(`letters-9-nearly-${name}`);
    // The letter stays picked, with the keyboard on its pin, until it is
    // answered.
    await evaluate(`document.querySelector('.letter-pin').focus()`);
    const had = await budget();
    const came = await playUntil(`document.querySelector('.letter-thanks') !== null`);
    const paid = await paidTag();
    // The thank-you as it comes, before the clock is stopped.
    await shot(`letters-10-thanks-${name}`);
    await pause(true);
    console.log(`thanks ${name}: picked and answered`, '| inspector', await shown('#inspector'), '| way', await shown('#inspector-way'), '| focus', await focus(), '| paid', paid);
    expect(!(await shown('#inspector')) && !(await shown('#inspector-way')), `${name}: the inspector of a letter picked goes when the letter is answered`);
    expect((await focus()) === 'stats-button', `${name}: the keyboard goes from the pin of an answered letter to the glance, with no count to go to`);
    expect(paid === PAID, `${name}: what the answer paid rises from the thank-you`);
    expect((await until(`document.querySelector('.letter-thanks .paid') === null`, 6000)), `${name}: what the answer paid goes once it has risen`);
    expect((await told(PAID_SAID)) === 1, `${name}: the read-out says what the answer paid`);
    console.log(`thanks ${name}:`, came, await thanks(), '| pins', await pins(), '|', await count(), '| budget', had, '->', await budget(), '| told', await told(towns.thanked));
    expect(came && (await thanks()).length === 1 && (await thanks())[0] === towns.thanked, `${name}: an answered letter leaves a thank-you`);
    expect((await pins()).length === 0 && (await count()) === '(hidden)', `${name}: the pin and the count go with the letter`);
    expect((await budget()) === had + towns.pays, `${name}: the answer pays $${towns.pays}`);
    expect((await told(towns.thanked)) === 1, `${name}: the thank-you is read out once`);
    expect(await apart(['.letter-thanks']), `${name}: the thank-you is in the window`);
    const mark = await box('.letter-thanks');
    await point(mark);
    await wait(200);
    console.log(`thanks ${name}: hover`, await chips());
    expect((await chips()) === `[${towns.thanked}]` && (await apart(['#note'])), `${name}: the pointer over the thank-you shows its line, in the window`);
    await shot(`letters-11-thanks-line-${name}`);
    await point({ x: mark.x, y: mark.y + 120 });
    await wait(200);
    expect((await chips()) === '(hidden)', `${name}: the line goes when the pointer leaves the thank-you`);
    // A press on the thank-you, by a finger on a phone: its line stays in
    // the note until the next press, and nothing under it is looked at.
    const elsewhere = { x: view.width - 30, y: view.height - 190 };
    if (view === PHONE) await fingerAt(mark);
    else await click(mark);
    await point(elsewhere);
    await wait(200);
    console.log(`thanks ${name}: pressed`, await chips(), '| inspector', await shown('#inspector'));
    expect((await chips()) === `[${towns.thanked}]` && !(await shown('#inspector')) && (await apart(['#note'])), `${name}: a press on the thank-you holds its line in the note and looks at nothing under it`);
    await shot(`letters-11-thanks-pressed-${name}`);
    if (view === PHONE) await fingerAt(elsewhere);
    else await click(elsewhere);
    expect((await chips()) === '(hidden)', `${name}: the next press lets the line of the thank-you go`);
    // The Escape key lets the line go too, and so does a tool taken in
    // hand: the line is not back when Look is.
    const pressThanks = async () => {
      if (view === PHONE) await fingerAt(mark);
      else await click(mark);
      await point(elsewhere);
      await wait(200);
      return (await chips()) === `[${towns.thanked}]`;
    };
    const heldAgain = await pressThanks();
    await escape();
    const afterEscape = await chips();
    const heldOnceMore = await pressThanks();
    await key('r', 'KeyR');
    await key('v', 'KeyV');
    await wait(200);
    console.log(`thanks ${name}: held`, heldAgain, '| after Escape', afterEscape, '| held', heldOnceMore, '| after a tool', await chips());
    expect(heldAgain && afterEscape === '(hidden)', `${name}: Escape lets the line of the thank-you go`);
    expect(heldOnceMore && (await chips()) === '(hidden)', `${name}: a tool taken in hand lets the line of the thank-you go for good`);
    await escape();
    await evaluate(`document.querySelector('.letter-thanks').focus()`);
    await wait(300);
    expect((await chips()) === `[${towns.thanked}]`, `${name}: the keyboard on the thank-you shows its line`);
    await evaluate('document.activeElement.blur()');
    await loadAgain();
    await pause(true);
    console.log(`thanks ${name}: loaded again`, await thanks(), '| said', await evaluate('window.said'));
    expect((await thanks())[0] === towns.thanked && (await told(writer)) === 0, `${name}: a save and a load show the same thank-you, and say nothing`);
    expect((await budget()) === had + towns.pays, `${name}: the pay is kept with the town`);
    if (view !== DESK) continue;
    // It fades towards the end of its day, and is gone after it: with the
    // pointer left still over it, the line goes from the note.
    await point(await box('.letter-thanks'));
    await wait(300);
    const read = (await chips()) === `[${towns.thanked}]`;
    await pause(false);
    await speed(8);
    const gone = await until(FADED, 45000);
    const faintest = await evaluate('window.faintest');
    await speed(NORMAL);
    console.log('thanks desk: faintest', faintest, '| gone', gone);
    expect(gone && faintest < 0.5, 'the thank-you fades and is gone after its day');
    await wait(500);
    console.log('thanks desk: gone under the pointer', read, '| note', await chips());
    expect(read && (await chips()) === '(hidden)', 'the line of a thank-you that is gone goes from the note, with the pointer still on its place');
  }

  // A letter whose writer's home comes down goes without a word, and
  // pays nothing. The count moves the camera to the pin, three pixels to
  // the metre, which tells where the home is on the screen.
  await size(DESK);
  await open(towns.nearly);
  await pause(true);
  await tap('#letters-button');
  await wait(500);
  await escape();
  const tip = await box('.letter-pin');
  const home = { x: tip.x + 3 * (towns.home[0] - towns.pin[0]), y: tip.bottom + 3 * (towns.home[1] - towns.pin[1]) };
  const had = await budget();
  const saidBefore = (await evaluate('window.said')).length;
  await key('x', 'KeyX');
  await click(home);
  await wait(500);
  const after = (await evaluate('window.said')).slice(saidBefore);
  console.log('gone      :', after, '| pins', await pins(), '|', await count(), '| thanks', await thanks());
  expect((await pins()).length === 0 && (await count()) === '(hidden)' && (await thanks()).length === 0, 'the letter goes with the home: no pin, no count, no thank-you');
  expect(String(after) === `${towns.homeName} removed` && (await budget()) === had, 'a letter that goes unanswered goes without a word and pays nothing');
  await shot('letters-12-gone-desk');
  await key('v', 'KeyV');

  // Free build: the same thank-you, and not a metre.
  await open(towns.nearly);
  await pause(true);
  // Two lines raised at once are both read out, with a full stop between.
  await evaluate(`(() => { const free = document.querySelector('#free-build'); free.click(); free.click(); })()`);
  await wait(200);
  console.log('two lines :', (await evaluate('window.said')).at(-1));
  expect((await evaluate('window.said')).at(-1) === 'Free build on: roads cost nothing. Free build off: roads cost money', 'two lines raised at once are both read out, in order');
  await evaluate(`document.querySelector('#stats-button').click()`);
  await wait(200);
  await tap('#free-build');
  await evaluate(`document.querySelector('#stats-button').click()`);
  await tap('#letters-button');
  await wait(500);
  console.log('free build:', await text('#inspector-text'));
  expect((await text('#inspector-text')).includes(`${towns.quick} of ${towns.drives} quick drives`) && !/\$\d/.test(await text('#inspector-text')), 'with free build on, the letter picked names no money');
  await escape();
  const free = await playUntil(`document.querySelector('.letter-thanks') !== null`);
  await shot('letters-13-thanks-free-build-desk');
  await pause(true);
  const freeSaid = await evaluate('window.said');
  console.log('free build:', free, await thanks(), '|', await text('#glance-budget'), '| said', freeSaid.filter((line) => line.includes(writer)));
  expect(free && (await thanks())[0] === towns.thanked && (await told(towns.thanked)) === 1, 'with free build on, the thank-you is the same and is read out once');
  expect((await text('#glance-budget')) === 'Free build' && (await text('#letter-pins')) === '' && !freeSaid.some((line) => line.includes(writer) && /\$\d/.test(line.replace(towns.thanked, ''))),
    'with free build on, nothing on the screen says that money was paid');

  // Less motion: no jump of the count, no pin that pops and no fade.
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  await open(towns.before);
  const calm = await playUntil(`document.querySelector('#letters-button').getClientRects().length > 0`);
  const pops = await evaluate(`[...document.querySelectorAll('.letter-pin')].map((pin) => getComputedStyle(pin).animationName).join()`);
  console.log('less motion: letter', calm, '| jumps', await evaluate('window.jumps'), '| pin animation', pops, '| told', await told(letter));
  expect(calm && (await evaluate('window.jumps')) === 0 && pops === 'none' && (await told(letter)) === 1, 'with less motion a letter comes with no jump and no pop, and is still read out');
  for (const view of [PHONE, DESK]) {
    const { name } = view;
    await size(view);
    await open(towns.nearly);
    const calmThanks = await playUntil(`document.querySelector('.letter-thanks') !== null`);
    // What it paid, how much of it shows and how high over its heart it
    // is: now, and a second on.
    const paidNow = () => evaluate(`(() => {
      const [heart, tag] = ['.letter-thanks', '.letter-thanks .paid'].map((name) => document.querySelector(name));
      return tag ? [tag.textContent, getComputedStyle(tag).opacity, Math.round(heart.getBoundingClientRect().top - tag.getBoundingClientRect().top)].join() : '';
    })()`);
    const paid = await paidNow();
    const inWindow = await apart(['.letter-thanks .paid']);
    await wait(1000);
    const paidLater = await paidNow();
    // The picture comes after the second look: on a slow machine it could
    // take the rest of the time that the tag shows.
    await shot(`letters-15-less-motion-paid-${name}`);
    const goes = await until(`document.querySelector('.letter-thanks .paid') === null`, 6000);
    console.log(`less motion ${name}: thanks`, calmThanks, '| paid', paid, '->', paidLater, '| in the window', inWindow, '| goes', goes, '| told', await told(PAID_SAID));
    expect(calmThanks && paid.startsWith(`${PAID},1,`) && paidLater === paid && inWindow && goes, `${name}: with less motion what the answer paid still shows, stands still, and goes`);
    expect((await told(PAID_SAID)) === 1, `${name}: with less motion the read-out says what the answer paid`);
    if (view !== DESK) continue;
    // The keyboard is on the thank-you when its day ends.
    await evaluate(`document.querySelector('.letter-thanks').focus()`);
    await speed(8);
    const still = await until(FADED, 45000);
    await speed(NORMAL);
    await wait(500);
    console.log('less motion: faintest', await evaluate('window.faintest'), '| gone', still, '| focus', await focus(), '| note', await chips());
    expect(still && (await evaluate('window.faintest')) === 1, 'with less motion the thank-you does not fade: it is there, then gone');
    expect((await focus()) === 'stats-button' && (await chips()) === '(hidden)', 'the keyboard goes from a thank-you that is gone to the glance, and its line goes from the note');
  }
  await send('Emulation.setEmulatedMedia', { features: [] });

  // High contrast: the pin, the count and the way are still to be told
  // from the roads.
  for (const view of [DESK, PHONE]) {
    await size(view);
    await open(towns.full);
    await pause(true);
    await send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] });
    await tap('#letters-button');
    await wait(500);
    const edge = await evaluate(`getComputedStyle(document.querySelector('.letter-pin .paper')).stroke`);
    console.log(`contrast ${view.name}: pin outline`, edge);
    expect(edge !== 'none' && (await tellsOf((await pins())[0].split(':')[0])), `${view.name}: in high contrast the pin keeps its outline and the letter is picked as ever`);
    await shot(`letters-14-high-contrast-${view.name}`);
    await send('Emulation.setEmulatedMedia', { features: [] });
    await escape();
  }
  await size(DESK);
}
