import { test, expect } from './fixtures.mjs';
import { DESK, PHONE, NARROW } from './browser.mjs';
import { letterTowns } from './letter-towns.mjs';
import { saves } from './saves.mjs';

test.describe.configure({ timeout: 150_000 });
let towns;
test.beforeAll(async () => {
  towns = await letterTowns();
});

const controls = ['#top .card', '#dock .card'];
const inspectorControls = ['#dock .card', '#time', '#stats-button', '#letters-button'];

async function listen(page) {
  await page.evaluate(() => {
    window.said = [];
    const announcer = document.querySelector('#announce');
    new MutationObserver(() => window.said.push(announcer.textContent))
      .observe(announcer, { childList: true, characterData: true, subtree: true });
    window.jumps = 0;
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...how) {
      if (this.id === 'letters-button') window.jumps += 1;
      return animate.apply(this, how);
    };
  });
}

async function open(page, game, view, town) {
  await game.size(view);
  // Leave via a linked map so pagehide cannot overwrite the prepared town.
  await game.reloads(() => page.goto('/?seed=1'));
  await saves(page).clear();
  await page.evaluate(save => {
    localStorage.clear();
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', save);
  }, town);
  await game.reloads(() => page.goto('/?play'));
  await listen(page);

  const pause = async on => {
    const button = page.locator('#pause');
    if ((await button.getAttribute('aria-pressed') === 'true') === on) return;
    // Keep focus on the pin or the control that inherited it.
    await button.dispatchEvent('click');
    await game.settle();
  };
  const playUntil = async (condition, timeout = 40_000) => {
    await pause(false);
    expect(await game.playUntil(condition, timeout), condition.name).toBe(true);
  };
  const loadAgain = async () => {
    await page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
    await game.reloads(() => page.reload());
    await listen(page);
    await pause(true);
  };
  const told = line => page.evaluate(line => window.said.filter(s => s.includes(line)).length, line);
  const pins = page.locator('.letter-pin');
  const count = page.locator('#letters-button');
  const picked = page.locator('.letter-pin[aria-pressed="true"]');
  const inspector = page.locator('#inspector');
  const thanks = page.locator('.letter-thanks');
  const inspect = async writer => {
    await expect(inspector).toBeVisible();
    await expect(page.locator('#inspector-name')).toHaveText(new RegExp('^' + writer));
    await expect(page.locator('#inspector-way')).toBeVisible();
  };
  const key = async name => {
    await page.keyboard.press(name);
    await game.settle();
  };
  const letter = towns.said.split(' as long')[0];
  const writer = letter.split(':')[0];
  const pay = '$' + towns.pays.toLocaleString('en-US');
  const paidLine = `${towns.thanked} ${pay} paid.`;
  return { pins, count, picked, inspector, thanks, pause, playUntil, loadAgain, told, inspect, key, letter, writer, pay, paidLine };
}

async function box(locator) {
  const { x, y, width, height } = await locator.boundingBox();
  return { x: x + width / 2, y: y + height / 2, bottom: y + height, width, height };
}

// Find a strip of canvas above the dock, ignoring pins over it.
async function openMap(page, x, y, height = 0) {
  return page.evaluate(({ x, y, height }) => {
    const onMap = y => document.elementsFromPoint(x, y).find(el => !el.closest('.letter-pin'))?.localName === 'canvas';
    const clear = y => {
      for (let up = 0; up <= height; up += 8) if (!onMap(y - up)) return false;
      return true;
    };
    for (; y > 0; y -= 10) if (clear(y)) return { x, y };
    throw Error('No open map above the dock');
  }, { x, y, height });
}

async function apart(page, these, those = []) {
  await expect.poll(() => page.evaluate(([these, those]) => {
    const boxes = names => names.flatMap(name => [...document.querySelectorAll(name)])
      .filter(el => el.getClientRects().length).map(el => el.getBoundingClientRect());
    const clear = (a, b) => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
    const inside = a => a.left >= 0 && a.top >= 0 && a.right <= innerWidth && a.bottom <= innerHeight;
    const others = boxes(those);
    return boxes(these).every((a, i, all) => inside(a) && others.every(b => clear(a, b)) && all.slice(i + 1).every(b => clear(a, b)));
  }, [these, those]), `${these} fit and stay clear of ${those}`).toBe(true);
}

// Touch and mouse share a page, including on desktop.
async function finger(game, target) {
  await game.cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  // Switching to touch changes the header layout. Locate buttons afterwards.
  const { x, y } = target.boundingBox ? await box(target) : target;
  await game.cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 0 }] });
  await game.cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await game.cdp.send('Emulation.setTouchEmulationEnabled', { enabled: false });
  await game.settle();
}

const arrival = () => document.querySelector('#letters-button').getClientRects().length > 0;
const answered = () => document.querySelector('.letter-thanks') !== null;
const faded = () => {
  const mark = document.querySelector('.letter-thanks');
  if (mark) window.faintest = Math.min(window.faintest ?? 1, Number(getComputedStyle(mark).opacity));
  return !mark;
};

for (const view of [DESK, PHONE]) {
  const { name, width, height } = view;
  test(`letter arrival, pin controls and saved zoom on ${name}`, { tag: '@letters' }, async ({ page, game }) => {
    const { pins, count, inspector, picked, letter, writer, told, pause, playUntil, inspect, key, loadAgain } =
      await open(page, game, view, towns.before);
    const { mouse, keyboard } = page;
    await expect(pins).toHaveCount(0);
    await expect(count).toBeHidden();
    await game.shot(`letters-1-none-${name}`);

    await playUntil(arrival);
    await pause(true);
    await expect(pins).toHaveCount(1);
    expect((await pins.getAttribute('aria-label')).startsWith(letter)).toBe(true);
    await expect(count).toHaveText('1 letter');
    expect(await told(letter)).toBe(1);
    expect(await page.evaluate(() => window.jumps)).toBe(1);
    await pause(false);
    await game.playFor(8, 4000);
    await pause(true);
    await expect(pins).toHaveCount(1);
    expect(await told(writer)).toBe(1);
    await apart(page, ['#letters-button', '#stats-button', '#time', '#overlays', '#town-warning']);
    await apart(page, ['.letter-pin']);
    await game.shot(`letters-2-pin-${name}`);

    const line = `[${await pins.getAttribute('aria-label')}]`;
    const pin = await box(pins);
    await mouse.move(pin.x, pin.y);
    await expect.poll(game.chips).toBe(line);
    await expect(inspector).toBeHidden();
    await apart(page, ['#note']);
    await game.shot(`letters-3-line-${name}`);
    await mouse.move(pin.x, pin.y + 120);
    await expect.poll(game.chips).toBe('(hidden)');
    await key('Tab');
    await expect(page.getByRole('application')).toBeFocused();
    await key('Tab');
    await expect(page.locator('.letter-pin:focus-visible')).toHaveClass('letter-pin');
    expect(await game.chips()).toBe(line);
    await expect(inspector).toBeHidden();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await game.shot(`letters-3-line-by-keyboard-${name}`);
    for (const action of ['Enter', 'Space']) {
      await key(action);
      await inspect(writer);
      await expect(picked).toHaveCount(1);
      expect(await game.chips()).toBe('(hidden)');
      await key('Escape');
      await expect(pins).toBeFocused();
      expect(await game.chips()).toBe(line);
      await expect(inspector).toBeHidden();
    }

    // Keyboard focus and the road tool share the same note.
    await keyboard.press('KeyR');
    const aside = await openMap(page, width - 30, height - 190);
    await mouse.move(aside.x, aside.y);
    await game.settle();
    expect(await game.chips()).not.toBe(line);
    await pins.blur();
    await pins.focus();
    expect(await game.toolInHand()).toBe('road');
    await expect.poll(game.chips).toBe(line);
    await mouse.move(aside.x - 2, aside.y);
    await game.settle();
    await expect(pins).toBeFocused();
    expect([line, '(hidden)']).not.toContain(await game.chips());
    await mouse.move(-5, -5);
    await game.settle();
    const noteAt = async () => ({ note: (await box(page.locator('#note'))).y, pin: (await box(pins)).y });
    const stood = await noteAt();
    await keyboard.press('KeyS', { delay: 120 });
    await game.settle();
    const went = await noteAt();
    expect(went.pin).toBeLessThan(stood.pin - 20);
    expect(Math.abs(went.note - stood.note - (went.pin - stood.pin))).toBeLessThanOrEqual(2);
    await keyboard.press('KeyW', { delay: 120 });
    await keyboard.press('KeyV');
    await pins.blur();
    await expect.poll(game.chips).toBe('(hidden)');
    await expect(inspector).toBeHidden();

    // The canvas handles pointer events at the pin, including drags.
    const clickPin = async () => {
      const { x, y } = await box(pins);
      await mouse.click(x, y);
    };
    await clickPin();
    await game.settle();
    await mouse.move(width - 30, height - 190);
    await inspect(writer);
    await expect(picked).toHaveCount(1);
    await expect(page.locator('#inspector-text')).toContainText(`0 of ${towns.drives} quick drives`);
    await apart(page, ['#inspector'], inspectorControls);
    await apart(page, ['.letter-pin'], controls);
    await game.shot(`letters-4-picked-${name}`);
    await key('Escape');
    await expect(inspector).toBeHidden();
    await expect(picked).toHaveCount(0);
    await clickPin();
    await expect(picked).toHaveCount(1);
    await mouse.click(width - 30, height - 190);
    await expect(picked).toHaveCount(0);
    await expect(page.locator('#inspector-way')).toBeHidden();
    await key('Escape');

    const from = await box(pins);
    await mouse.move(from.x, from.y);
    await mouse.down();
    for (const far of [20, 40]) await mouse.move(from.x - far, from.y - far);
    await mouse.up();
    await game.settle();
    const to = await box(pins);
    expect(Math.abs(to.x - from.x + 40)).toBeLessThanOrEqual(1);
    expect(Math.abs(to.bottom - from.bottom + 40)).toBeLessThanOrEqual(1);
    await expect(picked).toHaveCount(0);
    await expect(inspector).toBeHidden();

    // Drag from open canvas until the pin clears the road controls.
    await key('KeyR');
    const covered = await box(pins);
    const clear = await openMap(page, covered.x, covered.bottom, covered.height);
    if (clear.y !== covered.bottom) {
      await game.rightDrag(clear, { x: clear.x, y: 2 * clear.y - covered.bottom });
      await game.settle();
    }
    const start = await box(pins);
    await mouse.click(start.x, start.y);
    await expect(page.locator('#help')).toHaveText(/^Click to build this piece/);
    await expect(inspector).toBeHidden();
    await key('Escape');
    await key('Escape');

    for (const how of ['mouse', 'keyboard', 'finger']) {
      await keyboard.press('KeyD', { delay: 500 });
      await game.settle();
      if (how === 'mouse') await count.click();
      if (how === 'keyboard') await count.press('Enter');
      if (how === 'finger') await finger(game, count);
      await game.settle();
      await inspect(writer);
      await expect(picked).toHaveCount(1);
      expect(Math.abs((await box(pins)).x - width / 2), how).toBeLessThanOrEqual(2);
      await apart(page, ['.letter-pin'], controls);
      if (how === 'mouse') await game.shot(`letters-5-count-${name}`);
      await key('Escape');
      await expect(inspector).toBeHidden();
      await expect(picked).toHaveCount(0);
    }

    // The overlay button is hidden on desktop.
    await page.locator('#stats-button').dispatchEvent('click');
    await page.locator('#overlay-button').dispatchEvent('click');
    await game.settle();
    await expect(page.locator('#stats')).toBeVisible();
    await expect(page.locator('#overlays')).toHaveAttribute('data-open');
    await count.press('Enter');
    await expect(page.locator('#stats')).toBeHidden();
    await expect(page.locator('#overlays')).not.toHaveAttribute('data-open');
    await inspect(writer);
    await apart(page, ['#inspector'], inspectorControls);
    await key('Escape');

    await loadAgain();
    await expect(pins).toHaveCount(1);
    expect((await pins.getAttribute('aria-label')).startsWith(letter)).toBe(true);
    await expect(count).toHaveText('1 letter');
    expect(await told(writer)).toBe(0);
    expect(await page.evaluate(() => window.jumps)).toBe(0);
    await game.shot(`letters-6-loaded-again-${name}`);

    const before = await box(pins);
    for (const [zoomed, deltaY] of [['far-out', 6000], ['close-in', -9000]]) {
      // Moving the mouse here would enlarge the pin on hover.
      await game.cdp.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: before.x, y: before.bottom - 2, deltaX: 0, deltaY });
      await game.settle();
      const now = await box(pins);
      // Zooming in magnifies rounding at the farthest zoom by 200.
      const slack = deltaY > 0 ? 1 : 100;
      expect(now.width).toBe(before.width);
      expect(Math.abs(now.x - before.x)).toBeLessThanOrEqual(slack);
      expect(Math.abs(now.bottom - before.bottom)).toBeLessThanOrEqual(slack);
      await apart(page, ['.letter-pin']);
      await game.shot(`letters-6-zoomed-${zoomed}-${name}`);
    }
  });

  test(`cycling letters and removing a focused pin on ${name}`, { tag: '@letters' }, async ({ page, game }) => {
    const { pause, pins, count, told, inspect, key, picked, inspector } = await open(page, game, view, towns.full);
    await pause(true);
    await expect(pins).toHaveCount(towns.most);
    const lines = await pins.evaluateAll(pins => pins.map(pin => pin.ariaLabel));
    await expect(count).toHaveText(`${towns.most} letters`);
    expect(await told('')).toBe(0);
    await game.shot(`letters-7-three-${name}`);
    for (const turn of [...lines.keys(), 0]) {
      await count.click();
      await game.settle();
      await expect(pins.nth(turn)).toHaveAttribute('aria-pressed', 'true');
      await expect(picked).toHaveCount(1);
      await inspect(lines[turn].split(':')[0]);
      expect(Math.abs((await box(pins.nth(turn))).x - width / 2)).toBeLessThanOrEqual(2);
      await apart(page, ['#inspector'], inspectorControls);
      if (turn !== 1) continue;
      await game.shot(`letters-7-three-second-${name}`);
      if (view !== DESK) continue;
      await page.keyboard.press('KeyO');
      await game.shot('letters-7-three-traffic-desk', 800);
      for (let more = 0; more < 3; more++) await page.keyboard.press('KeyO');
    }
    await key('Escape');
    await page.keyboard.press('KeyJ');
    const pin = pins.first();
    const junction = await box(pin);
    await page.mouse.click(junction.x, junction.y);
    await game.settle();
    expect(await game.toolInHand()).toBe('junction');
    await expect(inspector).toBeHidden();
    await expect(picked).toHaveCount(0);
    await page.keyboard.press('KeyV');

    // The count centres the pin at three pixels per metre.
    await pin.focus();
    await expect(pin).toBeFocused();
    await expect.poll(game.chips).toBe(`[${lines[0]}]`);
    await game.settle();
    const first = await box(pin);
    const x = first.x + 3 * (towns.fullHome[0] - towns.fullPin[0]);
    const y = first.bottom - 2 + 3 * (towns.fullHome[1] - towns.fullPin[1]);
    await page.keyboard.press('KeyX');
    // Dispatch without moving focus so removal itself must transfer it.
    for (const [type, buttons] of [['pointerdown', 1], ['pointerup', 0]]) {
      await page.locator('canvas[data-tool]').dispatchEvent(type, { pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, button: 0, buttons });
    }
    await game.rewritten();
    await expect(pins).toHaveCount(lines.length - 1);
    await expect(count).toBeFocused();
    expect(await game.chips()).toBe('(hidden)');

    await count.click();
    await game.settle();
    await key('Escape');
    if ((await game.toolInHand()) !== 'bulldoze') await page.keyboard.press('KeyX');
    // Bulldoze opens a letter and removes nothing under its pin.
    const removals = await told('removed');
    expect(removals).toBeGreaterThan(0);
    const kept = await box(pin);
    await page.mouse.click(kept.x, kept.bottom - 4);
    await game.settle();
    expect(await game.toolInHand()).toBe('look');
    await expect(pin).toHaveAttribute('aria-pressed', 'true');
    await expect(inspector).toBeVisible();
    expect(await told('removed')).toBe(removals);
    await expect(pins).toHaveCount(lines.length - 1);
  });

  test(`payment, thank-you and reload on ${name}`, { tag: '@letters' }, async ({ page, game }) => {
    const { pause, count, pins, inspector, thanks, pay, paidLine, playUntil, told, key, loadAgain, writer } =
      await open(page, game, view, towns.nearly);
    await pause(true);
    await count.click();
    await game.settle();
    const details = page.locator('#inspector-text');
    await expect(details).toContainText(`${towns.quick} of ${towns.drives} quick drives`);
    await expect(details).toContainText(`and pay ${pay}`);
    await game.shot(`letters-9-nearly-${name}`);
    await pins.focus();
    const had = await game.budget();
    await playUntil(answered);
    const paid = thanks.locator('.paid');
    await expect(paid).toHaveText('+' + pay);
    await game.shot(`letters-10-thanks-${name}`);
    await pause(true);
    await expect(inspector).toBeHidden();
    await expect(page.locator('#inspector-way')).toBeHidden();
    await expect(page.locator('#stats-button')).toBeFocused();
    await expect(paid).toHaveCount(0, { timeout: 6000 });
    expect(await told(paidLine)).toBe(1);
    await expect(thanks).toHaveCount(1);
    await expect(thanks).toHaveAttribute('aria-label', towns.thanked);
    await expect(pins).toHaveCount(0);
    await expect(count).toBeHidden();
    expect(await game.budget()).toBe(had + towns.pays);
    expect(await told(towns.thanked)).toBe(1);
    await apart(page, ['.letter-thanks']);

    const line = `[${towns.thanked}]`;
    const mark = await box(thanks);
    await page.mouse.move(mark.x, mark.y);
    await expect.poll(game.chips).toBe(line);
    await apart(page, ['#note']);
    await game.shot(`letters-11-thanks-line-${name}`);
    await page.mouse.move(mark.x, mark.y + 120);
    await expect.poll(game.chips).toBe('(hidden)');
    // On a phone the rotation buttons can sit just above the dock.
    const elsewhere = await openMap(page, width - 30, height - 190);
    const hold = async () => {
      if (view === PHONE) await finger(game, mark);
      else await page.mouse.click(mark.x, mark.y);
      await page.mouse.move(elsewhere.x, elsewhere.y);
      await game.settle();
      expect(await game.chips()).toBe(line);
    };
    await hold();
    await expect(inspector).toBeHidden();
    await apart(page, ['#note']);
    await game.shot(`letters-11-thanks-pressed-${name}`);
    if (view === PHONE) await finger(game, elsewhere);
    else await page.mouse.click(elsewhere.x, elsewhere.y);
    await expect.poll(game.chips).toBe('(hidden)');
    await hold();
    await key('Escape');
    expect(await game.chips()).toBe('(hidden)');
    await hold();
    await page.keyboard.press('KeyR');
    await key('KeyV');
    expect(await game.chips()).toBe('(hidden)');
    await key('Escape');
    await thanks.focus();
    await expect.poll(game.chips).toBe(line);
    await thanks.blur();
    await loadAgain();
    await expect(thanks).toHaveAttribute('aria-label', towns.thanked);
    expect(await told(writer)).toBe(0);
    expect(await game.budget()).toBe(had + towns.pays);
    if (view !== DESK) return;
    const loaded = await box(thanks);
    await page.mouse.move(loaded.x, loaded.y);
    await expect.poll(game.chips).toBe(line);
    await playUntil(faded, 45_000);
    expect(await page.evaluate(() => window.faintest)).toBeLessThan(0.5);
    await game.rewritten();
    expect(await game.chips()).toBe('(hidden)');
  });
}

test('the count fits alongside all town notices', { tag: '@letters' }, async ({ page, game }) => {
  const { pause, count } = await open(page, game, PHONE, towns.full);
  await pause(true);
  await expect(count).toBeVisible();
  // Show the longest notices together, including those normally hidden.
  await page.evaluate(() => {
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
    // Only a generated town can miss shift income. Its last line sums up the
    // roads where other towns name the worst junction.
    show('#day-card .went + p', 'Operating result −$1,148. Includes deliveries +$1,240 and buses −$1,180. Separate repair relief +$490. Missed shift income: $1,320.');
    show('#day-card .worst', 'Townwide · 148 repeat commutes · 102 faster · average 148.3 s → 121.6 s. 96 of 148 drove on the edited roads.');
    document.querySelector('#day-card .worst').classList.add('road-summary');
  });
  const notices = ['#stats-button', '#letters-button', '#town-warning', '#keep-note', '#day-card'];
  for (const view of [DESK, PHONE, NARROW]) {
    await game.size(view);
    await apart(page, notices, ['#time', '#overlays', '#dock .card']);
    await game.shot(`letters-8-glance-full-${view.name}`);
  }
});

test('removing the writer’s home cancels a letter without payment', { tag: '@letters' }, async ({ page, game }) => {
  const { pins, thanks, count, pause, key } = await open(page, game, DESK, towns.nearly);
  await pause(true);
  await count.click();
  await game.settle();
  await key('Escape');
  const tip = await box(pins);
  const x = tip.x + 3 * (towns.home[0] - towns.pin[0]);
  const y = tip.bottom + 3 * (towns.home[1] - towns.pin[1]);
  const had = await game.budget();
  const before = await page.evaluate(() => window.said.length);
  await page.keyboard.press('KeyX');
  await page.mouse.click(x, y);
  await game.settle();
  await game.rewritten();
  await expect(pins).toHaveCount(0);
  await expect(count).toBeHidden();
  await expect(thanks).toHaveCount(0);
  expect(await page.evaluate(n => window.said.slice(n), before)).toEqual([`${towns.homeName} removed`]);
  expect(await game.budget()).toBe(had);
  await game.shot('letters-12-gone-desk');
  await page.keyboard.press('KeyV');
});

test('free build announces both toggles and gives thanks without money', { tag: '@letters' }, async ({ page, game }) => {
  const { pause, count, thanks, playUntil, key, told, writer } = await open(page, game, DESK, towns.nearly);
  await pause(true);
  // Both announcements must be raised in the same event loop turn.
  const free = page.locator('#free-build');
  await free.evaluate(button => {
    button.click();
    button.click();
  });
  await game.settle();
  expect(await page.evaluate(() => window.said.at(-1))).toBe('Free build on: roads cost nothing. Free build off: roads cost money');
  await page.locator('#settings-button').click();
  await free.click();
  await page.locator('#settings-close').click();
  await count.click();
  await game.settle();
  const details = page.locator('#inspector-text');
  await expect(details).toContainText(`${towns.quick} of ${towns.drives} quick drives`);
  await expect(details).not.toContainText(/\$\d/);
  await key('Escape');
  await playUntil(answered);
  await game.shot('letters-13-thanks-free-build-desk');
  await pause(true);
  await expect(thanks).toHaveAttribute('aria-label', towns.thanked);
  expect(await told(towns.thanked)).toBe(1);
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  await expect(page.locator('#letter-pins')).toHaveText('');
  const said = await page.evaluate(() => window.said);
  expect(said.filter(line => line.includes(writer) && /\$\d/.test(line.replace(towns.thanked, '')))).toEqual([]);
});

test('reduced motion announces a new letter without jumping or popping', { tag: '@letters' }, async ({ page, game }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { playUntil, pins, told, letter } = await open(page, game, DESK, towns.before);
  await playUntil(arrival);
  expect(await page.evaluate(() => window.jumps)).toBe(0);
  await expect(pins).toHaveCSS('animation-name', 'none');
  expect(await told(letter)).toBe(1);
});

for (const view of [PHONE, DESK]) {
  test(`reduced motion keeps the payment still on ${view.name}`, { tag: '@letters' }, async ({ page, game }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const { thanks, playUntil, pay, paidLine, told } = await open(page, game, view, towns.nearly);
    await playUntil(answered);
    const paid = thanks.locator('.paid');
    const payment = () => paid.evaluate(tag => ({
      text: tag.textContent,
      opacity: getComputedStyle(tag).opacity,
      offset: Math.round(tag.closest('.letter-thanks').getBoundingClientRect().top - tag.getBoundingClientRect().top),
    }));
    const first = await payment();
    expect(first).toMatchObject({ text: '+' + pay, opacity: '1' });
    await apart(page, ['.letter-thanks .paid']);
    // Measure a full second of stillness before the temporary tag goes.
    await page.waitForTimeout(1000);
    expect(await payment()).toEqual(first);
    await game.shot(`letters-15-less-motion-paid-${view.name}`);
    await expect(paid).toHaveCount(0, { timeout: 6000 });
    expect(await told(paidLine)).toBe(1);
    if (view !== DESK) return;
    await thanks.focus();
    await playUntil(faded, 45_000);
    await game.rewritten();
    expect(await page.evaluate(() => window.faintest)).toBe(1);
    await expect(page.locator('#stats-button')).toBeFocused();
    expect(await game.chips()).toBe('(hidden)');
  });

  test(`high contrast keeps the selected pin outlined on ${view.name}`, { tag: '@letters' }, async ({ page, game }) => {
    const { pins, count, inspect, pause, key } = await open(page, game, view, towns.full);
    await pause(true);
    await page.emulateMedia({ forcedColors: 'active' });
    await count.click();
    await game.settle();
    await expect(pins.first().locator('.paper')).not.toHaveCSS('stroke', 'none');
    await inspect((await pins.first().getAttribute('aria-label')).split(':')[0]);
    await game.shot(`letters-14-high-contrast-${view.name}`);
    await page.emulateMedia({ forcedColors: null });
    await key('Escape');
  });
}
