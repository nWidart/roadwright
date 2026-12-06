// The part of the browser check that looks at the letters from residents:
// a pin on the map for each, the count in the town at a glance, the letter
// picked with its writer's way to work, and the thank-you. It opens towns
// that `letter-towns.mjs` makes, each a little short of its news.
import { letterTowns } from './letter-towns.mjs';

const DESK = { name: 'desk', width: 1280, height: 717, deviceScaleFactor: 1, mobile: false };
const PHONE = { name: 'phone', width: 400, height: 780, deviceScaleFactor: 2, mobile: true };
const NARROW = { name: 'narrow', width: 320, height: 700, deviceScaleFactor: 2, mobile: true };

/** Checks the letters, with the helpers of the browser check. */
export async function checkLetters({ send, evaluate, expect, shot, text, shown, key, tap, mouse, chips, speed, wait, port }) {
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
    await send('Page.navigate', { url: `http://localhost:${port}/?seed=1` });
    await wait(1500);
    await evaluate(`localStorage.clear(); localStorage.setItem('roadwright-muted', '1'); localStorage.setItem('roadwright.town', ${JSON.stringify(town)})`);
    await send('Page.navigate', { url: `http://localhost:${port}/` });
    await wait(3000);
    await listen();
  };
  /** Keeps the town as when the page is hidden, and loads the page again. */
  const loadAgain = async () => {
    await evaluate(`window.dispatchEvent(new Event('pagehide'))`);
    await send('Page.reload');
    await wait(3000);
    await listen();
  };
  /** Waits until `holds` is true in the page, for `most` ms at the most. */
  const until = async (holds, most = 40000) => {
    for (let waited = 0; waited < most; waited += 200) {
      if (await evaluate(holds)) return true;
      await wait(200);
    }
    return false;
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
    await speed(1);
    return came;
  };
  const pins = () => evaluate(`[...document.querySelectorAll('.letter-pin')].map((pin) => pin.ariaLabel)`);
  const thanks = () => evaluate(`[...document.querySelectorAll('.letter-thanks')].map((mark) => mark.ariaLabel)`);
  const count = async () => ((await shown('#letters-button')) ? await text('#letters-button') : '(hidden)');
  const told = (start) => evaluate(`window.said.filter((line) => line.startsWith(${JSON.stringify(start)})).length`);
  const budget = async () => Number((await text('#glance-budget')).split(' ')[0]);
  /** Where an element is in the window, or null if it does not show. */
  const box = (selector, nth = 0) => evaluate(`(() => {
    const found = document.querySelectorAll('${selector}')[${nth}];
    if (!found || found.getClientRects().length === 0) return null;
    const { left, top, right, bottom } = found.getBoundingClientRect();
    return { left, top, right, bottom, x: (left + right) / 2, y: (top + bottom) / 2 };
  })()`);
  const point = (place) => mouse('mouseMoved', place, { button: 'none' });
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
  const enter = async () => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', text: '\r', windowsVirtualKeyCode: 13 });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
    await wait(500);
  };
  /** A finger on the middle of an element. */
  const finger = async (selector) => {
    const { x, y } = await box(selector);
    await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 0 }] });
    await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    await wait(500);
  };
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
    await speed(8);
    await wait(4000);
    await speed(1);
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
    await escape();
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
    expect((await text('#inspector-text')).includes('0 of 2 quick drives'), `${name}: the inspector says how far the letter is from an answer`);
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

    // A tool that builds takes no notice of a pin: the press is its own.
    await key('r', 'KeyR');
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
    const from = await tip();
    for (const [zoomed, deltaY] of [['far-out', 6000], ['close-in', -9000]]) {
      await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: from.x, y: from.y, deltaX: 0, deltaY });
      await wait(500);
      const now = await tip();
      console.log(`letters ${name}: zoomed ${zoomed}`, from, '->', now);
      const slack = deltaY > 0 ? 1 : 100;
      expect(now.wide === from.wide && Math.abs(now.x - from.x) <= slack && Math.abs(now.y - from.y) <= slack && (await apart(['.letter-pin'])),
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
    expect(lines.length === 3 && (await count()) === '3 letters' && (await told('')) === 0, `${name}: a town with three letters shows three pins and "3 letters", untold`);
    await shot(`letters-7-three-${name}`);
    for (const turn of [0, 1, 2, 0]) {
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
    show('#day-card .went + p', 'The crew earned 148 m of road. 40 m of that comes with every day.');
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
    expect((await text('#inspector-text')).includes('1 of 2 quick drives') && (await text('#inspector-text')).includes('60 m of road'),
      `${name}: a letter one quick drive from its answer says so, and what the answer pays`);
    await shot(`letters-9-nearly-${name}`);
    await escape();
    const had = await budget();
    const came = await playUntil(`document.querySelector('.letter-thanks') !== null`);
    // The thank-you as it comes, before the clock is stopped.
    await shot(`letters-10-thanks-${name}`);
    await pause(true);
    console.log(`thanks ${name}:`, came, await thanks(), '| pins', await pins(), '|', await count(), '| budget', had, '->', await budget(), '| told', await told(towns.thanked));
    expect(came && (await thanks()).length === 1 && (await thanks())[0] === towns.thanked, `${name}: an answered letter leaves a thank-you`);
    expect((await pins()).length === 0 && (await count()) === '(hidden)', `${name}: the pin and the count go with the letter`);
    expect((await budget()) === had + 60, `${name}: the answer pays 60 m of road`);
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
    await evaluate(`document.querySelector('.letter-thanks').focus()`);
    await wait(300);
    expect((await chips()) === `[${towns.thanked}]`, `${name}: the keyboard on the thank-you shows its line`);
    await evaluate('document.activeElement.blur()');
    await loadAgain();
    await pause(true);
    console.log(`thanks ${name}: loaded again`, await thanks(), '| said', await evaluate('window.said'));
    expect((await thanks())[0] === towns.thanked && (await told(writer)) === 0, `${name}: a save and a load show the same thank-you, and say nothing`);
    expect((await budget()) === had + 60, `${name}: the pay is kept with the town`);
    if (view !== DESK) continue;
    // It fades towards the end of its day, and is gone after it.
    await pause(false);
    await speed(8);
    const gone = await until(FADED, 45000);
    const faintest = await evaluate('window.faintest');
    await speed(1);
    console.log('thanks desk: faintest', faintest, '| gone', gone);
    expect(gone && faintest < 0.5, 'the thank-you fades and is gone after its day');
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
  expect(String(after) === 'Cottage removed' && (await budget()) === had, 'a letter that goes unanswered goes without a word and pays nothing');
  await shot('letters-12-gone-desk');
  await key('v', 'KeyV');

  // Free build: the same thank-you, and not a metre.
  await open(towns.nearly);
  await evaluate(`document.querySelector('#stats-button').click()`);
  await wait(200);
  await tap('#free-build');
  await evaluate(`document.querySelector('#stats-button').click()`);
  await tap('#letters-button');
  await wait(500);
  console.log('free build:', await text('#inspector-text'));
  expect((await text('#inspector-text')).includes('1 of 2 quick drives') && !/\d m\b/.test(await text('#inspector-text')), 'with free build on, the letter picked names no metres');
  await escape();
  const free = await playUntil(`document.querySelector('.letter-thanks') !== null`);
  await shot('letters-13-thanks-free-build-desk');
  await pause(true);
  const freeSaid = await evaluate('window.said');
  console.log('free build:', free, await thanks(), '|', await text('#glance-budget'), '| said', freeSaid.filter((line) => line.startsWith(writer)));
  expect(free && (await thanks())[0] === towns.thanked && (await told(towns.thanked)) === 1, 'with free build on, the thank-you is the same and is read out once');
  expect((await text('#glance-budget')) === 'Free build' && (await text('#letter-pins')) === '' && !freeSaid.some((line) => line.startsWith(writer) && / m\b/.test(line.replace(towns.thanked, ''))),
    'with free build on, nothing on the screen says that metres were paid');

  // Less motion: no jump of the count, no pin that pops and no fade.
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  await open(towns.before);
  const calm = await playUntil(`document.querySelector('#letters-button').getClientRects().length > 0`);
  const pops = await evaluate(`[...document.querySelectorAll('.letter-pin')].map((pin) => getComputedStyle(pin).animationName).join()`);
  console.log('less motion: letter', calm, '| jumps', await evaluate('window.jumps'), '| pin animation', pops, '| told', await told(letter));
  expect(calm && (await evaluate('window.jumps')) === 0 && pops === 'none' && (await told(letter)) === 1, 'with less motion a letter comes with no jump and no pop, and is still read out');
  await open(towns.nearly);
  const calmThanks = await playUntil(`document.querySelector('.letter-thanks') !== null`);
  await speed(8);
  const still = await until(FADED, 45000);
  await speed(1);
  console.log('less motion: thanks', calmThanks, '| faintest', await evaluate('window.faintest'), '| gone', still);
  expect(calmThanks && still && (await evaluate('window.faintest')) === 1, 'with less motion the thank-you does not fade: it is there, then gone');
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
