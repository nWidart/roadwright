import { readFileSync } from 'node:fs';
import { initSync, Sim } from '../app/src/pkg/sim_wasm.js';

// Start with the linked hamlet and an empty browser, as in browser-check.
export async function checkSandbox({ budget, click, evaluate, expect, key, port, reloads, send, shot, shown, tap, text, until }) {
  initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
  const button = '#sandbox-button';
  const dialog = '#sandbox-dialog';
  const yes = dialog + ' button[value="yes"]';
  const cancel = dialog + ' button[value="no"]';
  const confirm = () => reloads(() => tap(yes));
  const saved = () => evaluate("localStorage.getItem('roadwright.town')");
  const locked = () => evaluate("document.querySelectorAll('#options input:disabled, input[name=road-level]:disabled').length");
  const checkReload = async () => {
    await reloads(() => send('Page.reload'));
    await free();
    // Check what the new page actually loaded by saving it again.
    const snapshot = await evaluate(`window.dispatchEvent(new Event('pagehide'));
      JSON.parse(sessionStorage.getItem('roadwright.town')).game`);
    const game = Sim.load(Buffer.from(snapshot, 'base64'));
    expect(game.roads().length > 0 && game.free_build() && !game.deck_enabled(), 'reloaded sandbox still has the free road');
    expect(game.unlocked_tiles().length === 2 * (2 * game.tile_info()[4] + 1) ** 2, 'every map tile is unlocked');
    game.free();
  };
  const road = async () => {
    await key('r', 'KeyR');
    await click(90, 425);
    await click(460, 425);
    await key('Escape', 'Escape');
    expect(await evaluate("document.querySelector('#undo').ariaDisabled === 'false'"), 'built a road');
  };
  const free = async () => {
    expect(await evaluate("document.querySelector('#free-build')?.hidden === true"), 'sandbox cannot turn off free roads');
    expect(!(await shown('#towns')), 'a temporary sandbox cannot replace a named save');
    expect((await text(button)) === 'Exit sandbox' && (await text('#glance-budget')) === 'Free build', 'sandbox is labelled');
    expect(!(await shown('#mission-card')) && !(await shown('#guide')) && (await locked()) === 0, 'all tools, no goals');
    await key('b', 'KeyB');
    expect(!(await shown('#deck-tray')) && (await shown('#options')), 'choose buildings without a deck');
    await key('v', 'KeyV');
  };

  if (!(await evaluate("!!document.querySelector('#sandbox-button')"))) {
    expect(false, 'desktop offers a sandbox');
    return;
  }
  await tap(button);
  expect((await text(dialog)).includes('free') && (await text(dialog)).includes('tab'), 'explains cost and saving');
  await shot('sandbox-start');
  for (const type of ['keyDown', 'keyUp']) {
    await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  }
  expect(await until("document.activeElement.id === 'sandbox-button'", 2000), 'Escape returns focus');
  expect((await saved()) === null && (await shown('#mission-card')), 'cancelling leaves the link alone');

  await tap(button);
  await confirm();
  await free();
  await road();
  await checkReload();
  expect((await saved()) === null && !(await shown('#keep-this')), 'reload never promotes a sandbox to the normal town');
  await tap(button);
  await confirm();
  expect((await shown('#mission-card')) && (await budget()) > 0, 'exit to ordinary play with no save');

  expect((await text('#map-link')) === 'The first hamlet', 'exit without a save returns to the original map');
  expect(await evaluate("document.querySelector('#free-build')?.hidden === false"), 'ordinary play offers free build again');
  const start = await budget();
  await road();
  const spent = await budget();
  expect(spent < start && (await locked()) > 0, 'ordinary roads cost money and tools are locked');
  await evaluate(`window.store = Storage.prototype.setItem;
    Storage.prototype.setItem = function(key, value) {
      if (this === localStorage && key === 'roadwright.town') throw new DOMException('Full', 'QuotaExceededError');
      window.store.call(this, key, value);
    }`);
  await tap(button);
  await tap(yes);
  expect(await until("document.querySelector('#sandbox-error').textContent.length > 0", 2000), 'warn if saving fails');
  expect((await shown(dialog)) && (await budget()) === spent, 'stay with the unsaved road');
  await evaluate('Storage.prototype.setItem = window.store');
  await confirm();
  const town = await saved();
  expect(JSON.parse(town)?.map === 'hamlet', 'latest town saved before leaving');
  await free();
  await road();
  await checkReload();
  await shot('sandbox-reload');
  await tap(button);
  await tap(cancel);
  expect(await until("document.activeElement.id === 'sandbox-button'"), 'cancel exit returns focus');
  expect((await saved()) === town && !(await shown('#keep-this')), 'editing, reload and cancel leave the town intact');
  await tap(button);
  await shot('sandbox-exit');
  await confirm();
  expect((await budget()) === spent && (await locked()) > 0 && (await shown('#mission-card')), 'return to the same budget and level');
  expect((await text('#map-link')) === 'The first hamlet' && (await evaluate('location.search')) === '', 'return to the kept map');
  expect(await evaluate("sessionStorage.getItem('roadwright.town') === null"), 'exit discards the sandbox');
  await key('b', 'KeyB');
  expect(await shown('#deck-tray'), 'normal deck restored');

  // A link may have a different map from the saved town. Its sandbox
  // must leave even a crash marker on the regular town alone.
  const link = (query) => reloads(() => send('Page.navigate', { url: `http://localhost:${port}/?${query}` }));
  await link('seed=3');
  const original = await saved();
  await evaluate("localStorage.setItem('roadwright.town.opening', '1')");
  await tap(button);
  await confirm();
  expect((await text('#map-link')) === 'Map 3', 'sandbox uses the linked map');
  await free();
  await reloads(() => send('Page.reload'));
  await free();
  expect((await saved()) === original && (await evaluate("localStorage.getItem('roadwright.town.opening')")) === '1',
    'opening a linked sandbox leaves the ordinary save and crash marker alone');
  await evaluate("localStorage.removeItem('roadwright.town.opening')");
  await tap(button);
  await confirm();
  expect((await text('#map-link')) === 'The first hamlet' && (await budget()) === spent, 'exit returns to the saved map');

  await link('map=hamlet');
  await evaluate("sessionStorage.setItem('roadwright.town', 'broken')");
  await link('map=hamlet&sandbox');
  await road();
  await tap('#keep-this');
  await tap('#keep-instead button[value="yes"]');
  expect(await until("document.querySelector('#keep-note').hidden", 2000), 'replace a broken sandbox');
  await checkReload();
  await tap(button);
  await confirm();

  // The sandbox must also return to a named save when there is no original slot.
  await link('seed=4');
  await evaluate(`localStorage.setItem('roadwright.save.42', localStorage.getItem('roadwright.town'));
    localStorage.setItem('roadwright.active', 'roadwright.save.42');
    localStorage.removeItem('roadwright.town')`);
  await reloads(() => send('Page.reload'));
  await tap(button);
  await confirm();
  await free();
  await tap(button);
  await confirm();
  expect(await evaluate("location.search === '' && localStorage.getItem('roadwright.active') === 'roadwright.save.42'"),
    'exit returns to the named save');
  expect((await text('#map-link')) === 'The first hamlet' && (await budget()) === spent, 'named town survives sandbox');
  await link('map=hamlet');
  const kept = await evaluate("localStorage.getItem('roadwright.save.42')");
  await road();
  expect(await shown('#keep-this'), 'linked map offers to replace the saved town');
  await tap(button);
  expect(!(await shown(yes)) && (await text(dialog)).includes('unsaved'), 'protect edits on a linked map');
  await tap(cancel);
  expect((await evaluate("localStorage.getItem('roadwright.save.42')")) === kept && (await shown('#keep-this')), 'keep both the saved and linked towns');

  for (const width of [1024, 1280, 1440]) {
    await send('Emulation.setDeviceMetricsOverride', { width, height: 768, deviceScaleFactor: 1, mobile: false });
    await shot('sandbox-' + width);
    await tap(button);
    expect(await shown(dialog), 'sandbox reachable at ' + width);
    await tap(cancel);
  }
}
