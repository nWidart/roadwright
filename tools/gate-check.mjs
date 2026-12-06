// The part of the browser check that looks at the gates at the edge of
// the town: a road sign by each gate on the map, the gate picked with the
// mouse and with the keyboard, the switch that opens both, the crossings
// counted in the inspector, the toll on the day's card, and the gates
// shut again. It plays the first hamlet, whose gates stand across the
// ends of its main street.

const DESK = { name: 'desk', width: 1280, height: 717, deviceScaleFactor: 1, mobile: false };
const PHONE = { name: 'phone', width: 400, height: 780, deviceScaleFactor: 2, mobile: true };

/** Checks the gates, with the helpers of the browser check. */
export async function checkGates({ send, evaluate, expect, shot, text, shown, key, mouse, speed, wait, port }) {
  const size = async ({ name, ...metrics }) => {
    await send('Emulation.setDeviceMetricsOverride', metrics);
    await wait(500);
  };
  /** Opens the first hamlet afresh, with the sound off. Everything the
   *  game reads out from then on is in `said`. */
  const open = async () => {
    await send('Page.navigate', { url: `http://localhost:${port}/?map=hamlet` });
    await wait(1500);
    await evaluate(`localStorage.clear(); localStorage.setItem('roadwright-muted', '1')`);
    await send('Page.navigate', { url: `http://localhost:${port}/?map=hamlet` });
    await wait(3000);
    await listen();
  };
  const listen = () => evaluate(`(() => {
    window.said = [];
    const announcer = document.querySelector('#announce');
    new MutationObserver(() => window.said.push(announcer.textContent)).observe(announcer, { childList: true, characterData: true, subtree: true });
  })()`);
  /** Keeps the town as when the page is hidden, and opens it again. */
  const loadAgain = async () => {
    await evaluate(`window.dispatchEvent(new Event('pagehide'))`);
    await send('Page.navigate', { url: `http://localhost:${port}/` });
    await wait(3000);
    await listen();
  };
  /** Waits until `holds` is true in the page, for `most` ms at the most. */
  const until = async (holds, most = 60000) => {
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
  const playUntil = async (holds, most) => {
    await pause(false);
    await speed(8);
    const came = await until(holds, most);
    await speed(1);
    await pause(true);
    return came;
  };
  /** What each sign says, as it is read out. */
  const signs = () => evaluate(`[...document.querySelectorAll('.gate-sign')].map((sign) => sign.ariaLabel)`);
  const signsOpen = () => evaluate(`[...document.querySelectorAll('.gate-sign')].map((sign) => sign.hasAttribute('data-open'))`);
  /** Where an element is in the window, or null if it does not show. */
  const box = (selector, nth = 0) => evaluate(`(() => {
    const found = document.querySelectorAll('${selector}')[${nth}];
    if (!found || found.getClientRects().length === 0) return null;
    const { left, top, right, bottom } = found.getBoundingClientRect();
    return { left, top, right, bottom, x: (left + right) / 2, y: (top + bottom) / 2 };
  })()`);
  /** Whether every element of `these` that shows is in the window. */
  const inWindow = (these) => evaluate(`[...document.querySelectorAll('${these}')].every((found) => {
    const a = found.getBoundingClientRect();
    return a.left >= 0 && a.top >= 0 && a.right <= innerWidth && a.bottom <= innerHeight;
  })`);
  const click = async (place) => {
    await mouse('mouseMoved', place, { button: 'none' });
    await mouse('mousePressed', place, { buttons: 1 });
    await mouse('mouseReleased', place);
    await wait(300);
  };
  const escape = async () => {
    await key('Escape', 'Escape');
    await wait(200);
  };
  const pressKey = async (key, text, windowsVirtualKeyCode) => {
    const code = key === ' ' ? 'Space' : key;
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, text, windowsVirtualKeyCode });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode });
    await wait(500);
  };
  const tab = async () => {
    for (const type of ['keyDown', 'keyUp']) {
      await send('Input.dispatchKeyEvent', { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    }
    await wait(200);
  };
  /** Tabs on until the keyboard is on a sign, from the start of the page. */
  const tabToSign = async () => {
    await evaluate('document.activeElement.blur()');
    for (let tries = 0; tries < 12; tries++) {
      await tab();
      if (await evaluate(`document.activeElement.matches('.gate-sign')`)) return true;
    }
    return false;
  };
  /** Zooms in on the gate under the second sign for a shot, and out again. */
  const closeUp = async (name) => {
    const sign = await box('.gate-sign', 1);
    const gate = { x: sign.x, y: sign.bottom + 12 };
    await send('Input.dispatchMouseEvent', { type: 'mouseWheel', ...gate, deltaX: 0, deltaY: -900 });
    await wait(400);
    await shot(name);
    await send('Input.dispatchMouseEvent', { type: 'mouseWheel', ...gate, deltaX: 0, deltaY: 900 });
    await wait(400);
  };
  /** A real press on the switch in the inspector. */
  const pressSwitch = async () => click(await box('#gate-switch'));
  /** What the note by the pointer says, and where it is. */
  const note = () => evaluate(`(() => { const n = document.querySelector('#note'); if (n.hidden) return null; const r = n.getBoundingClientRect(); return { said: n.textContent, left: r.left, top: r.top }; })()`);
  /** Whether the note stands at the foot of a sign: just below and to
   *  the side of it. */
  const atFoot = (found, sign) => found !== null && Math.abs(found.top - sign.bottom) <= 40 && Math.abs(found.left - sign.x) <= 60 + (sign.right - sign.left);
  const inspected = async () => ((await shown('#inspector')) ? `${await text('#inspector-name')} | ${await text('#inspector-text')}` : '(none)');
  const switchOn = () => evaluate(`document.querySelector('#gate-switch').ariaChecked`);
  const toldOf = (words) => evaluate(`window.said.some((said) => said.includes(${JSON.stringify(words)}))`);
  /** The words of the day's card, or '' while it does not show. */
  const card = () => evaluate(`(() => { const card = document.querySelector('#day-card'); return card.hidden ? '' : [...card.querySelectorAll('p')].filter((p) => !p.hidden).map((p) => p.textContent).join(' | '); })()`);

  // The whole round, on a desk.
  await size(DESK);
  await open();
  const shut = await signs();
  console.log('gate desk: signs', shut);
  expect(shut.length === 2 && shut.every((said) => /^Gate to \w+: shut$/.test(said)) && shut[0] !== shut[1], 'desk: two gates, each a sign naming its own town, both shut');
  expect(await inWindow('.gate-sign'), 'desk: both signs show in the window');
  await shot('gate-1-shut-desk');
  await closeUp('gate-1-shut-close-desk');

  // The pointer over a sign: its line in the note at the sign, a hand,
  // and the post stays on the kerb as the sign grows.
  const before = await box('.gate-sign');
  await mouse('mouseMoved', { x: before.x, y: before.top + 8 }, { button: 'none' });
  await wait(300);
  const hovered = await box('.gate-sign');
  const hoverNote = await note();
  const cursor = await evaluate(`getComputedStyle(document.querySelector('canvas')).cursor`);
  console.log('gate desk: hover', hoverNote?.said, '| foot', Math.round(before.bottom), '->', Math.round(hovered.bottom), '| cursor', cursor);
  expect(hoverNote?.said === shut[0] && atFoot(hoverNote, hovered), 'desk: the pointer over a sign shows its line by the sign');
  expect(Math.abs(hovered.bottom - before.bottom) <= 1 && Math.abs(hovered.x - before.x) <= 1, 'desk: a hovered sign grows about the foot of its post');
  expect(cursor === 'pointer', 'desk: the pointer is a hand over a sign');
  await shot('gate-1-hover-desk');

  // A drag that starts on a sign moves the map, and picks nothing.
  await mouse('mousePressed', { x: before.x, y: before.top + 8 }, { buttons: 1 });
  for (const far of [20, 40]) await mouse('mouseMoved', { x: before.x - far, y: before.top + 8 - far }, { buttons: 1 });
  await mouse('mouseReleased', { x: before.x - 40, y: before.top + 8 - 40 });
  await wait(300);
  const dragged = await box('.gate-sign');
  console.log('gate desk: drag from a sign', Math.round(before.x), '->', Math.round(dragged.x), '|', await inspected());
  expect(Math.abs(dragged.x - before.x + 40) <= 1 && !(await shown('#inspector')), 'desk: a drag that starts on a sign moves the map and picks nothing');

  // With the road tool in hand a press on a sign is the tool's; with the
  // bulldozer the sign does not take the pointer.
  await key('r', 'KeyR');
  await click(await box('.gate-sign'));
  console.log('gate desk: road tool on a sign', await inspected(), '|', await text('#help'));
  expect(!(await shown('#inspector')), 'desk: with the road tool a press on a sign does not pick the gate');
  await escape();
  await escape();
  await key('x', 'KeyX');
  const under = await box('.gate-sign');
  await mouse('mouseMoved', { x: under.x, y: under.top + 8 }, { button: 'none' });
  await wait(200);
  expect(!(await evaluate(`document.querySelector('.gate-sign').hasAttribute('data-hover')`)), 'desk: with the bulldozer a sign is not marked to be pressed');
  await key('v', 'KeyV');
  await mouse('mouseMoved', { x: 5, y: 400 }, { button: 'none' });

  // The keyboard on a sign: its line by the sign, which follows the sign
  // as the keys move the map.
  expect(await tabToSign(), 'desk: Tab comes to a sign');
  const focusedSign = await evaluate(`[...document.querySelectorAll('.gate-sign')].indexOf(document.activeElement)`);
  const keyNote = await note();
  expect(keyNote !== null && atFoot(keyNote, await box('.gate-sign', focusedSign)), 'desk: the keyboard on a sign shows its line by the sign');
  await key('s', 'KeyS', 0, 150);
  await wait(300);
  const movedNote = await note();
  const movedSign = await box('.gate-sign', focusedSign);
  console.log('gate desk: keys move the map', keyNote?.top, '->', movedNote?.top);
  expect(movedNote !== null && movedNote.top < keyNote.top - 20 && atFoot(movedNote, movedSign), 'desk: the line follows the sign as the map moves');
  await key('w', 'KeyW', 0, 150);
  await evaluate('document.activeElement.blur()');
  await wait(200);

  // Picked with the mouse: on its sign.
  await click(await box('.gate-sign'));
  console.log('gate desk: picked by mouse', await inspected(), '| switch', await switchOn());
  const name = shut[0].split(':')[0];
  expect((await text('#inspector-name')) === name, 'desk: a press on a sign picks its gate');
  expect((await text('#inspector-text')).includes('Shut. Open it and through drivers cross the town, and pay a toll at midnight'), 'desk: a shut gate says what opening it does');
  expect((await shown('#gate-switch')) && (await switchOn()) === 'false', 'desk: the switch shows, off');
  expect(await evaluate(`document.querySelector('.gate-sign').getAttribute('aria-pressed') === 'true'`), 'desk: the sign of the gate picked is pressed');
  await shot('gate-2-picked-desk');
  await escape();
  expect(!(await shown('#inspector')), 'desk: Escape puts the gate away');

  // Picked with the mouse on the gate itself, on the map, under the sign.
  const foot = await box('.gate-sign', 1);
  await click({ x: foot.x, y: foot.bottom + 12 });
  console.log('gate desk: picked on the map', await inspected());
  expect((await text('#inspector-name')) === shut[1].split(':')[0], 'desk: a press on the gate itself picks it');
  await escape();

  // Picked with the keyboard, and the switch pressed with it.
  expect(await tabToSign(), 'desk: Tab comes to a sign');
  await pressKey('Enter', '\r', 13);
  console.log('gate desk: picked by keyboard', await inspected());
  expect((await text('#inspector-name')).startsWith('Gate to '), 'desk: Enter on a sign picks its gate');
  await evaluate(`document.querySelector('#gate-switch').focus()`);
  await pressKey(' ', ' ', 32);
  console.log('gate desk: opened', await signs(), '| switch', await switchOn(), '|', await inspected());
  expect((await signsOpen()).every(Boolean) && (await switchOn()) === 'true', 'desk: the switch opens both gates, on the map and in the inspector');
  expect((await text('#inspector-text')).startsWith('Open: through drivers cross the town'), 'desk: the inspector says the gate is open');
  expect(await toldOf('open: through drivers come at the next rush'), 'desk: opening the gates is read out');
  await shot('gate-3-open-desk');
  await closeUp('gate-3-open-close-desk');

  // The gates stay open when the town is opened again.
  await loadAgain();
  console.log('gate desk: opened again', await signs());
  expect((await signsOpen()).every(Boolean), 'desk: a town opened again keeps its gates open');
  await click(await box('.gate-sign'));
  expect((await switchOn()) === 'true', 'desk: the switch of a town opened again is on');

  // Time runs until a crossing ends: the inspector counts it, in the
  // glance's unit, and draws the through drivers' usual way.
  const crossed = await playUntil(`document.querySelector('#inspector-text').textContent.includes('in good time')`, 90000);
  console.log('gate desk: crossed', crossed, await text('#clock'), '|', await inspected(), '| way', await shown('#inspector-way'));
  expect(crossed && (await text('#inspector-text')).includes('times as long as on empty roads'), 'desk: the inspector counts the crossings today, in times as long as on empty roads');
  expect((await text('#inspector-text')).includes(' come and go.'), 'desk: the inspector tells the through drivers');
  expect(await shown('#inspector-way'), 'desk: the usual way through is drawn and named in the key');
  await shot('gate-4-crossings-desk');

  // Midnight: the day's card has the toll line.
  const ended = await playUntil(`!document.querySelector('#day-card').hidden`, 90000);
  const told = await card();
  console.log('gate desk: card', ended, '|', told);
  expect(ended && /\d+ of \d+ crossings? in good time: toll \d+ m\./.test(told), 'desk: the day\'s card has the toll line');
  expect(await toldOf('in good time: toll'), 'desk: the toll line is read out with the card');
  await shot('gate-5-card-desk');

  // Shut: nobody new comes through. The next day ends with no crossings,
  // and its card no toll line.
  await pressSwitch();
  console.log('gate desk: shut', await signs(), '|', await inspected());
  expect((await signsOpen()).every((open) => !open) && (await switchOn()) === 'false', 'desk: the switch shuts both gates');
  await evaluate(`document.querySelector('#day-card').querySelector('.close').click()`);
  const nextDay = await playUntil(`!document.querySelector('#day-card').hidden`, 90000);
  const quiet = await card();
  console.log('gate desk: the day after', nextDay, '|', quiet, '|', await inspected());
  expect(nextDay && !quiet.includes('crossing'), 'desk: with the gates shut nobody new comes: the next card has no toll line');
  await shot('gate-6-shut-again-desk');
  await escape();

  // With less motion: the same, and the way still drawn, standing still.
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  await click(await box('.gate-sign'));
  await pressSwitch();
  const still = await playUntil(`document.querySelector('#inspector-text').textContent.includes('in good time')`, 90000);
  console.log('gate less motion:', still, await inspected());
  expect(still && (await shown('#inspector-way')) && (await signsOpen()).every(Boolean), 'less motion: the gates open and the way through shows');
  await shot('gate-7-less-motion');
  await send('Emulation.setEmulatedMedia', { features: [] });
  await escape();

  // At phone width: the keyboard brings a sign into view, and the
  // inspector with its switch fits.
  await size(PHONE);
  await open();
  expect(await tabToSign(), 'phone: Tab comes to a sign');
  await pressKey('Enter', '\r', 13);
  const picked = await evaluate(`[...document.querySelectorAll('.gate-sign')].findIndex((sign) => sign.getAttribute('aria-pressed') === 'true')`);
  const sign = await box('.gate-sign', picked);
  console.log('gate phone:', await inspected(), '| sign', sign && [Math.round(sign.left), Math.round(sign.top)]);
  expect((await text('#inspector-name')).startsWith('Gate to ') && (await shown('#gate-switch')), 'phone: Enter on a sign picks its gate, with the switch');
  expect(await inWindow('#inspector'), 'phone: the inspector is in the window');
  const panel = await box('#inspector');
  const clear = sign && (sign.bottom <= panel.top || sign.top >= panel.bottom || sign.right <= panel.left || sign.left >= panel.right);
  expect(sign && sign.left >= 0 && sign.right <= PHONE.width && clear, 'phone: the sign picked is in the window, clear of the inspector');
  await pressSwitch();
  const after = await box('.gate-sign', picked);
  const panelAfter = await box('#inspector');
  const clearAfter = after.bottom <= panelAfter.top || after.top >= panelAfter.bottom || after.right <= panelAfter.left || after.left >= panelAfter.right;
  console.log('gate phone: opened', await inspected());
  expect((await signsOpen()).every(Boolean), 'phone: the switch opens the gates');
  expect((await inWindow('#inspector')) && clearAfter, 'phone: once open, the inspector is in the window and clear of the sign');
  await shot('gate-8-phone');
  await size(DESK);
}
