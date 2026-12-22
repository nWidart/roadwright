import { test, expect } from './fixtures.mjs';
import { DESK, PHONE } from './browser.mjs';
import { saves, full, restore } from './saves.mjs';

const open = (page, game, query = '') => game.reloads(() => page.goto('/' + (query || '?play')));
const keptMap = async page => JSON.parse(await saves(page).read()).map;
const opening = page => page.evaluate(() => localStorage.getItem('roadwright.town.opening'));

async function hide(page, game) {
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    delete document.hidden;
  });
  await game.settle();
}

async function buildRoad(page) {
  await page.keyboard.press('KeyR');
  // Recovery starts on a random map. Try another stretch if water blocks the first.
  for (const [x, y] of [[450, 150], [680, 150], [450, 450], [680, 450], [560, 300]]) {
    await page.mouse.click(x, y);
    await page.mouse.click(x + 100, y);
    await page.keyboard.press('Escape');
    if ((await page.locator('#announce').textContent()).startsWith('Road built')) break;
  }
  await expect(page.locator('#announce')).toHaveText(/^Road built/);
  await page.keyboard.press('KeyV');
}

async function savedHamlet(page, game, seed) {
  await buildRoad(page);
  await hide(page, game);
  const files = saves(page);
  await expect.poll(files.read).not.toBeNull();
  await open(page, game, '?seed=' + seed);
  return files.read();
}

async function minutes(page) {
  const clock = await page.locator('#clock').textContent();
  const [, day, hour, minute] = clock.match(/Day (\d+)\s*(\d+):(\d+)/).map(Number);
  return (day - 1) * 1440 + hour * 60 + minute;
}

async function desktopAndPhoneShots(game, name) {
  await game.shot(name);
  await game.size(PHONE);
  await game.shot(name + '-phone');
  await game.size(DESK);
}

async function replace(page) {
  await page.locator('#keep-this').click();
  await page.locator('#keep-instead button[value=yes]').click();
  await expect(page.locator('#keep-note')).toBeHidden();
}

test('a linked map earns money without overwriting the hamlet', { tag: '@town' }, async ({ page, game }) => {
  const hamlet = await savedHamlet(page, game, 3);
  const note = page.locator('#keep-note');
  await expect(note).toBeHidden();
  const start = await game.budget();
  await buildRoad(page);
  await expect(page.locator('#keep-note-text')).toHaveText(`This town is not kept. Your town of ${JSON.parse(hamlet).people} people is.`);
  await expect(page.locator('#keep-this')).toBeVisible();
  await expect(page.locator('#keep-note-close')).toBeHidden();
  await expect(page.locator('#keep-retry')).toBeHidden();
  await expect(page).toHaveURL('/?seed=3');
  await expect.poll(game.budget).toBeLessThan(start);
  const spent = await game.budget();
  expect(await game.nextCard(), 'the first day ended').toBe(true);
  const card = page.locator('#day-card');
  await card.hover();
  await expect(card).toContainText(/Operating result \+\$[\d,]+/);
  const paid = Number(/Operating result \+\$([\d,]+)/.exec(await card.textContent())[1].replaceAll(',', ''));
  expect(paid).toBeGreaterThan(0);
  await expect.poll(game.budget).toBe(spent + paid);

  for (const [size, shot] of [[DESK, 'both-1-not-kept-day-card'], [PHONE, 'both-2-not-kept-day-card-phone']]) {
    await game.size(size);
    const boxes = [];
    for (const selector of ['#stats-button', '#keep-note', '#day-card', '#clock']) {
      const element = page.locator(selector);
      await expect(element).toBeInViewport({ ratio: 1 });
      const box = await element.boundingBox();
      for (const other of boxes) {
        expect(box.x + box.width <= other.x || other.x + other.width <= box.x ||
          box.y + box.height <= other.y || other.y + other.height <= box.y, selector + ' overlaps another card').toBe(true);
      }
      boxes.push(box);
    }
    await game.shot(shot);
  }
  await game.size(DESK);
  await card.locator('.close').click();
  const files = saves(page);
  await hide(page, game);
  expect(await files.read()).toBe(hamlet);
  await game.reloads(() => page.reload());
  expect(await files.read()).toBe(hamlet);
  await expect(page.locator('#map-link')).toHaveText('Map 3');
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
  await expect(note).toBeHidden();
  await open(page, game);
  await expect(page.locator('#map-link')).toHaveText('The first hamlet');
});

test('replacement asks first and restores focus on cancellation', { tag: '@town' }, async ({ page, game }) => {
  const hamlet = await savedHamlet(page, game, 2);
  await buildRoad(page);
  const button = page.locator('#keep-this');
  const dialog = page.locator('#keep-instead');
  const no = dialog.locator('button[value=no]');
  const unchanged = async () => {
    await expect(dialog).toBeHidden();
    await expect(button).toBeVisible();
    await expect(button).toBeFocused();
    await expect(page).toHaveURL('/?seed=2');
    expect(await saves(page).read()).toBe(hamlet);
  };
  await button.click();
  await expect(dialog).toBeVisible();
  await expect(page.locator('#keep-instead-lost')).toHaveText(`Your town of ${JSON.parse(hamlet).people} people will be replaced.`);
  await game.shot('keep-3-asks-first');
  await page.keyboard.press('KeyX');
  expect(await game.toolInHand()).toBe('look');
  await hide(page, game);
  expect(await saves(page).read()).toBe(hamlet);
  await no.click();
  await unchanged();
  await button.click();
  await page.keyboard.press('Escape');
  await unchanged();
  await button.click();
  await expect(dialog).toBeVisible();
  await page.mouse.click(1100, 600);
  await unchanged();

  // A drag from an answer is not an outside click.
  await button.click();
  await no.hover();
  await page.mouse.down();
  await page.mouse.move(1100, 600);
  await page.mouse.up();
  await expect(dialog).toBeVisible();
  // Escape cancels an outside press, even across a new opening.
  await page.mouse.down();
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await unchanged();
  await button.click();
  await dialog.dispatchEvent('click', { clientX: 5, clientY: 5 });
  await expect(dialog).toBeVisible();
  await dialog.locator('button[value=yes]').click();
  await expect(page.locator('#keep-note')).toBeHidden();
  await expect(page).toHaveURL('/?play');
  expect(await keptMap(page)).toBe(2);
});

async function flipFreeBuild(page) {
  await page.locator('#settings-button').click();
  await page.locator('#free-build').click();
  await page.locator('#settings-close').click();
}

test('replacing the hamlet preserves the camera, buildings, budget and clock', { tag: '@town' }, async ({ page, game }) => {
  await savedHamlet(page, game, 2);
  const start = await game.budget();
  await diagonalRoad(page);
  await page.keyboard.press('KeyB');
  // Walk out from the midpoint along the normal to the road.
  let building;
  for (const distance of [10, -10, 14, -14, 18]) {
    const x = 660 - 50 * distance / 130;
    const y = 275 + 120 * distance / 130;
    await page.mouse.move(x, y);
    const hint = await game.chips();
    if (hint === '(hidden)' || hint.startsWith('REFUSED')) continue;
    await page.mouse.click(x, y);
    building = [x, y];
    break;
  }
  expect(building).toBeDefined();
  await page.keyboard.press('KeyV');
  await game.wheelAt({ x: 660, y: 275 }, -300);
  const zoom = Math.exp(300 * 0.0015);
  const standing = async () => {
    await page.keyboard.press('KeyX');
    const hints = [];
    for (const [x, y] of [building, [710, 296]]) {
      await page.mouse.move(660 + (x - 660) * zoom, 275 + (y - 275) * zoom);
      hints.push(await game.chips());
    }
    await page.keyboard.press('KeyV');
    await page.mouse.move(640, 120);
    expect(hints).not.toContain('(hidden)');
    return hints;
  };
  await expect.poll(game.budget).toBeLessThan(start);
  const money = await game.budget();
  await flipFreeBuild(page);
  const built = await standing();
  await game.shot('keep-0-not-kept');
  await replace(page);
  await game.reloads(() => page.reload());
  await expect(page.locator('#map-link')).toHaveText('Map 2');
  await expect(page.locator('#keep-note')).toBeHidden();
  expect(await standing()).toEqual(built);
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  await flipFreeBuild(page);
  await expect(page.locator('#clock-day')).toHaveText('Day 1');
  await expect.poll(game.budget).toBe(money);

  await game.playFor(8, 5000);
  await page.locator('#pause').click();
  const before = await standing();
  const time = await minutes(page);
  const people = await page.locator('#glance-people').textContent();
  await game.shot('keep-1-before');
  await hide(page, game);
  await open(page, game);
  await game.shot('keep-2-opened-again');
  await expect(page.locator('#map-link')).toHaveText('Map 2');
  await expect(page.locator('#map-link')).toHaveAttribute('href', /\?seed=2$/);
  expect(await standing()).toEqual(before);
  const after = await minutes(page);
  expect(after).toBeGreaterThanOrEqual(time);
  expect(after).toBeLessThanOrEqual(time + 120);
  await expect(page.locator('#glance-people')).toHaveText(people);
  await expect(page.locator('#keep-note')).toBeHidden();
  await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'false');
  await expect.poll(() => opening(page), { timeout: 10000 }).toBeNull();
});

async function diagonalRoad(page) {
  await page.keyboard.press('KeyR');
  await page.mouse.click(600, 250);
  await page.mouse.click(720, 300);
  await page.keyboard.press('Escape');
  await expect(page.locator('#announce')).toHaveText(/^Road built/);
}

async function savedMap(page, game) {
  await open(page, game, '?seed=2');
  await diagonalRoad(page);
  await game.playFor(8, 5000);
  await hide(page, game);
  await expect.poll(saves(page).read).not.toBeNull();
}

test('new map and replay links leave the saved town intact', { tag: '@town' }, async ({ page, game }) => {
  await savedMap(page, game);
  const before = await minutes(page);
  for (const link of ['#new-map', '#map-link']) {
    await page.locator('#stats-button').click();
    await game.reloads(() => page.locator(link).click());
    const name = await page.locator('#map-link').textContent();
    if (link === '#new-map') expect(name).not.toBe('Map 2');
    else expect(name).toBe('Map 2');
    await expect(page).toHaveURL('/?seed=' + name.slice(4));
    expect(await minutes(page)).toBeLessThan(before);
    expect(await keptMap(page)).toBe(2);
    await open(page, game);
    await expect(page.locator('#map-link')).toHaveText('Map 2');
    expect(await minutes(page)).toBeGreaterThanOrEqual(before);
  }
});

// Leave from an untouched link so pagehide cannot replace the planted save.
async function plant(page, game, town, { crashed = false, query = '' } = {}) {
  await open(page, game, '?seed=1');
  await saves(page).clear();
  await page.evaluate(({ town, crashed }) => {
    localStorage.setItem('roadwright.town', town);
    if (crashed) localStorage.setItem('roadwright.town.opening', '1');
    else localStorage.removeItem('roadwright.town.opening');
  }, { town, crashed });
  await open(page, game, query);
}

test('a camera far off the map falls back to the fitted view', { tag: '@town' }, async ({ page, game }) => {
  test.setTimeout(90000);
  await savedMap(page, game);
  const town = JSON.parse(await saves(page).read());
  const roadsSeen = async camera => {
    await plant(page, game, JSON.stringify({ ...town, camera }));
    await expect(page.locator('#map-link')).toHaveText('Map 2');
    await page.keyboard.press('KeyX');
    const seen = [];
    for (let y = 180; y <= 520; y += 40) {
      for (let x = 300; x <= 1000; x += 50) {
        await page.mouse.move(x, y);
        if ((await game.chips()).includes('of road')) seen.push([x, y]);
      }
    }
    return seen;
  };
  const fitted = await roadsSeen(null);
  expect(fitted.length).toBeGreaterThan(0);
  expect(await roadsSeen({ x: 1e6, y: -1e6, zoom: 2 })).toEqual(fitted);
});

test('a damaged town stays until the player replaces it', { tag: '@town' }, async ({ page, game }) => {
  await savedMap(page, game);
  const before = await minutes(page);
  const files = saves(page);
  const town = await files.read();
  const letter = town.length - 40;
  const damaged = town.slice(0, letter) + (town[letter] === 'A' ? 'B' : 'A') + town.slice(letter + 1);
  await plant(page, game, damaged);
  await game.shot('keep-4-could-not-open');
  const message = page.locator('#keep-note-text');
  await expect(message).toHaveText(/^The saved town could not be opened/);
  await expect(page.locator('#keep-retry')).toBeHidden();
  await expect(page.locator('#keep-this')).toBeHidden();
  await expect(page.locator('#map-link')).not.toHaveText('Map 2');
  expect(await minutes(page)).toBeLessThan(before);
  await page.locator('#keep-note-close').click();
  await expect(page.locator('#keep-note')).toBeHidden();
  await buildRoad(page);
  await expect(message).toBeVisible();
  await expect(message).toHaveText('The saved town could not be opened. This is a new map. It is not kept.');
  await expect(page.locator('#keep-retry')).toBeHidden();
  await hide(page, game);
  expect(await files.read()).toBe(damaged);
  await page.locator('#keep-this').click();
  await expect(page.locator('#keep-instead-lost')).toHaveText(`Your town of ${JSON.parse(town).people} people will be replaced.`);
  await page.locator('#keep-instead button[value=yes]').click();
  await expect(page.locator('#keep-note')).toBeHidden();
  const replaced = await keptMap(page);
  expect(replaced).not.toBe(2);
  await open(page, game);
  await expect(page.locator('#map-link')).toHaveText('Map ' + replaced);
  await expect(page.locator('#keep-note')).toBeHidden();
});

test('an unreadable save has no population in the replacement question', { tag: '@town' }, async ({ page, game }) => {
  await plant(page, game, 'not a town');
  await buildRoad(page);
  await page.locator('#keep-this').click();
  await expect(page.locator('#keep-instead-lost')).toHaveText('The saved town will be replaced.');
  await page.locator('#keep-instead button[value=no]').click();
  expect(await saves(page).read()).toBe('not a town');
});

async function afterCrash(page, game) {
  await savedMap(page, game);
  const town = await saves(page).read();
  await plant(page, game, town, { crashed: true });
  await expect(page.locator('#keep-note-text')).toHaveText(/^Your town did not open last time/);
  await expect(page.locator('#map-link')).not.toHaveText('Map 2');
  await expect(page.locator('#keep-retry')).toBeVisible();
  await expect(page.locator('#keep-this')).toBeHidden();
  return town;
}

for (const built of [false, true]) {
  test('retry recovers a crashed town ' + (built ? 'after building' : 'without building'), { tag: '@town' }, async ({ page, game }) => {
    const town = await afterCrash(page, game);
    if (built) {
      await buildRoad(page);
      await expect(page.locator('#keep-note-text')).toHaveText('Your town did not open last time. This is a new map. It is not kept.');
      await expect(page.locator('#keep-retry')).toBeVisible();
      await expect(page.locator('#keep-this')).toBeVisible();
      await desktopAndPhoneShots(game, 'keep-6-did-not-open-built');
    } else {
      await game.shot('keep-5-did-not-open');
    }
    await hide(page, game);
    expect(await saves(page).read()).toBe(town);
    expect(await opening(page)).toBe('1');
    await game.reloads(() => page.locator('#keep-retry').click());
    await expect(page.locator('#map-link')).toHaveText('Map 2');
    await expect(page.locator('#keep-note')).toBeHidden();
    expect(await saves(page).read()).toBe(town);
  });
}

test('only confirmed replacement clears the crash marker', { tag: '@town' }, async ({ page, game }) => {
  const town = await afterCrash(page, game);
  await buildRoad(page);
  await page.locator('#keep-this').click();
  await page.locator('#keep-instead button[value=no]').click();
  expect(await saves(page).read()).toBe(town);
  expect(await opening(page)).toBe('1');
  await expect(page.locator('#keep-retry')).toBeVisible();
  await expect(page.locator('#keep-this')).toBeVisible();
  await replace(page);
  expect(await opening(page)).toBeNull();
  expect(await keptMap(page)).not.toBe(2);
});

test('a failed autosave warns and leaves the previous save intact', { tag: '@town' }, async ({ page, game }) => {
  await savedMap(page, game);
  await open(page, game);
  const files = saves(page);
  const town = await files.read();
  await page.evaluate(full);
  await hide(page, game);
  await expect(page.locator('#keep-note-text')).toHaveText('Could not autosave. Check browser space and other tabs. Export your town before leaving.');
  await expect(page.locator('#keep-note-close')).toBeVisible();
  expect(await files.read()).toBe(town);
  await page.evaluate(restore);
});

const smallTown = people => JSON.stringify({ map: 2, camera: null, people, game: '' });

test('a linked town can retry replacement after a quota failure', { tag: '@town' }, async ({ page, game }) => {
  const small = smallTown(300);
  await plant(page, game, small, { query: '?seed=3' });
  await buildRoad(page);
  const message = page.locator('#keep-note-text');
  await expect(message).toHaveText('This town is not kept. Your town of 300 people is.');
  await desktopAndPhoneShots(game, 'keep-7-not-kept');
  await page.evaluate(full);
  await page.locator('#keep-this').click();
  await expect(page.locator('#keep-instead-lost')).toHaveText('Your town of 300 people will be replaced.');
  await page.locator('#keep-instead button[value=yes]').click();
  await expect(message).toHaveText('This town could not be kept. Your town of 300 people is still kept.');
  await game.shot('keep-8-no-room');
  expect(await saves(page).read()).toBe(small);
  await expect(page.locator('#keep-this')).toBeVisible();
  await expect(page).toHaveURL('/?seed=3');
  await page.evaluate(restore);
  await replace(page);
  expect(await keptMap(page)).toBe(3);
  await expect(page).toHaveURL('/?play');
});

test('a saved town with one resident names one person', { tag: '@town' }, async ({ page, game }) => {
  await plant(page, game, smallTown(1), { query: '?seed=3' });
  await buildRoad(page);
  await expect(page.locator('#keep-note-text')).toBeVisible();
  await expect(page.locator('#keep-note-text')).toHaveText('This town is not kept. Your town of 1 person is.');
});

const bringBack = page => page.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })));

test('a restored page reloads the town saved since it left', { tag: '@town' }, async ({ page, game }) => {
  const hamlet = await savedHamlet(page, game, 3);
  await buildRoad(page);
  await replace(page);
  expect(await keptMap(page)).toBe(3);
  const files = saves(page);
  await files.clear();
  await page.evaluate(value => localStorage.setItem('roadwright.town', value), hamlet);
  await game.reloads(() => bringBack(page));
  expect(await files.read()).toBe(hamlet);
  await expect(page.locator('#map-link')).toHaveText('The first hamlet');
  await expect(page.locator('#keep-note')).toBeHidden();
});

test('a restored linked map keeps its unsaved edits', { tag: '@town' }, async ({ page, game }) => {
  const hamlet = await savedHamlet(page, game, 3);
  await buildRoad(page);
  // A kept page starts reloading immediately on pageshow.
  await Promise.all([
    expect(page.waitForEvent('framenavigated', { timeout: 1000 })).rejects.toThrow(/Timeout/),
    bringBack(page),
  ]);
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'false');
  await expect(page.locator('#keep-this')).toBeVisible();
  await expect(page).toHaveURL('/?seed=3');
  expect(await saves(page).read()).toBe(hamlet);
});

test('the first edit adopts a linked map even if undone', { tag: '@town' }, async ({ page, game }) => {
  await open(page, game, '?seed=3');
  await hide(page, game);
  expect(await saves(page).read()).toBeNull();
  await buildRoad(page);
  await expect(page).toHaveURL('/?play');
  await expect(page.locator('#keep-note')).toBeHidden();
  await page.keyboard.press('Control+KeyZ');
  await expect(page.locator('#undo')).toHaveAttribute('aria-disabled', 'true');
  // Check that pagehide queues the adopted map even after undo. A real
  // navigation can tear down the old page before its transaction finishes.
  await page.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pagehide')));
  const queued = await saves(page).run("return (await get(tx.objectStore('pending').getAll())).map(entry => entry.town.map)");
  expect(queued).toContain(3);
  await game.reloads(() => page.reload());
  await expect(page.locator('#map-link')).toHaveText('Map 3');
  await expect(page).toHaveURL('/?play');
});
