import { saves } from './saves.mjs';
// Run with the built game and an empty screenshot folder:
// node tools/browser-check.mjs /path/to/folder library
import { execFileSync } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';

export async function checkLibrary({ dir, send, evaluate, expect, shot, text, shown, tap, wait, until, reloads, port, key, command }) {
  const go = (query = '') => reloads(() => send('Page.navigate', { url: `http://localhost:${port}/${query}` }));
  const { read, run, all } = saves(send);
  const saved = async () => JSON.stringify(await all());
  const setName = (name) => evaluate(`document.querySelector('#town-name').value = ${JSON.stringify(name)}`);
  const open = async () => {
    assert(await shown('#towns'), 'Towns is on the desktop');
    await tap('#towns');
    assert(await shown('#library'));
    assert(await until("document.querySelector('#town-name') === document.activeElement", 2000));
  };
  const names = async () => {
    assert(await until("!document.querySelector('#library').inert", 3000));
    return evaluate("Array.from(document.querySelectorAll('#town-list strong'), el => el.textContent)");
  };
  const legacy = execFileSync(process.execPath, ['tools/desktop-check.mjs', '--saves'], { encoding: 'utf8' }).split('\n')[0];
  await evaluate(`localStorage.setItem('roadwright.town', ${JSON.stringify(legacy)})`);
  await go();
  await tap('#pause');
  await open();
  expect(JSON.parse(await read()).game === JSON.parse(legacy).game && !await evaluate('localStorage["roadwright.town"]'), 'listing the old save leaves it intact');
  await send('Input.insertText', { text: 'West' });
  await tap('#town-save');
  assert(await until("document.querySelector('#town-status').textContent.includes('Saved')"));
  assert.match(await text('#town-preview'), /KB/);
  const west = await read();
  assert.equal(JSON.parse(west).name, 'West');
  await tap('#town-copy');
  await setName('East');
  await tap('#town-save');
  assert.deepEqual(await names(), ['East']);
  assert.match(await text('#town-status'), /Open.*East/);
  await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: resolve(dir) });
  await tap('#town-export');
  const path = resolve(dir, 'West.json');
  for (let i = 0; i < 50 && !existsSync(path); i++) await wait(100);
  const file = JSON.parse(readFileSync(path, 'utf8'));
  assert.equal(file.game, JSON.parse(west).game);
  const choose = async (data) => {
    await evaluate(`(() => {
      const input = document.querySelector('#town-file');
      const transfer = new DataTransfer();
      transfer.items.add(new File([${JSON.stringify(data)}], 'town.json'));
      input.files = transfer.files;
      input.dispatchEvent(new Event('change'));
    })()`);
    assert(await until("!document.querySelector('#library').hasAttribute('aria-busy')", 12000));
  };
  const before = await saved();
  assert(!await evaluate("document.querySelector('#library').textContent.includes('Playtest')"));
  await tap('#town-close');
  await key('`', 'Backquote');
  assert.match(await command('playtest 3'), /5.*10.*18.*25.*100/);
  assert(!await shown('#library'));
  await evaluate("window.realWorker = window.Worker; window.Worker = class { constructor() { throw new Error('offline'); } }");
  await command('playtest 5');
  await evaluate('window.Worker = window.realWorker');
  assert.match(await text('#town-action'), /Could not load Level 5/);
  assert(!await shown('#town-saves') && !await shown('#town-name'));
  await tap('#town-cancel');
  assert.equal(await saved(), before);
  await key('`', 'Backquote');
  const preview = async level => {
    await command('playtest ' + level);
    assert(await until("document.querySelector('#town-confirm').offsetWidth > 0", 12000));
    assert(!await shown('#dev-console'));
    assert.equal(await text('#town-confirm'), 'Start playtest');
    assert((await text('#town-action')).includes('Level ' + level));
    assert(!await shown('#town-name') && !await shown('#town-saves'));
  };
  for (const level of [5, 10, 18, 25, 100]) {
    await preview(level);
    assert.match(await text('#town-preview'), /West/);
    if (level === 100) await shot('playtest');
    await tap('#town-cancel');
    assert(!await shown('#library'));
    assert.equal(await saved(), before);
    await key('`', 'Backquote');
  }
  await preview(100);
  assert.equal(await evaluate('document.activeElement.id'), 'town-confirm');
  const failActivation = async button => {
    await evaluate(`window.write = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function(key, value) {
      if (this.name === 'meta') throw new DOMException('Full', 'QuotaExceededError');
      return window.write.apply(this, arguments);
    }`);
    await tap(button);
    assert(await until("document.querySelector('#town-status').textContent.includes('space')", 3000));
    await evaluate('IDBObjectStore.prototype.put = window.write');
  };
  await failActivation('#town-confirm');
  assert.match(await text('#town-status'), /space/);
  assert.equal(await saved(), before);
  await reloads(() => tap('#town-confirm'));
  assert.match(await text('#glance-people'), /5663 people/);
  await tap('#pause');
  await shot('alderhaven');
  // Zooming out from a fitted city must not bring the camera closer.
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 600, y: 350, deltaX: 0, deltaY: 600 });
  await wait(200);
  await open();
  assert.equal(await evaluate("document.querySelector('#town-name').value"), 'Alderhaven');
  await tap('#town-save');
  assert(await until("document.querySelector('#town-status').textContent.includes('Saved')"));
  const zoom = JSON.parse(await read(await read('roadwright.active'))).camera.zoom;
  assert(zoom < 0.2, 'the full city still fits in the window');
  assert.deepEqual(await names(), ['East', 'West']);
  await reloads(() => tap('#town-list li:last-child .town-open'));
  assert.match(await text('#glance-people'), /15 people/);
  await tap('#pause');
  await open();
  await tap('#town-list li:first-child .town-remove');
  await tap('#town-confirm');
  assert.deepEqual(await names(), ['East']);
  const beforeImport = await saved();
  for (const bad of ['{', { ...file, map: -1 }, { ...file, camera: { x: 1 } }, { ...file, game: 'AAAA' },
    { ...file, people: 1 }, { ...file, name: 7 }, { ...file, game: '???' },
    { ...file, game: file.game.slice(0, -8) + 'AAAAAAAA' }]) {
    await choose(typeof bad === 'string' ? bad : JSON.stringify(bad));
    expect(!(await shown('#town-confirm')) && (await text('#town-status')).includes('could not'), 'reject invalid file');
    assert.equal(await saved(), beforeImport);
  }
  await choose(JSON.stringify(file));
  assert(await shown('#town-confirm'));
  expect((await text('#town-preview')).includes('15 people'), 'preview shows the population');
  expect(await evaluate("document.querySelector('#town-name').value !== 'West'"), 'suggest an unused name');
  await shot('import');
  await tap('#town-cancel');
  assert.equal(await saved(), beforeImport);
  await choose(JSON.stringify(file));
  await setName('East');
  await tap('#town-confirm');
  expect((await text('#town-status')).includes('already'), 'reject duplicate names');
  assert.equal(await saved(), beforeImport);
  await setName('North');
  await tap('#town-confirm');
  assert.deepEqual(await names(), ['East', 'North']);
  expect(await read() === JSON.parse(beforeImport)['roadwright.town'], 'import leaves the original alone');
  for (const width of [1024, 1280, 1440]) {
    await send('Emulation.setDeviceMetricsOverride', { width, height: width === 1024 ? 768 : 850, deviceScaleFactor: 1, mobile: false });
    await wait(200);
    await shot('towns-' + width);
    expect(await evaluate("document.querySelector('#library').scrollWidth <= document.querySelector('#library').clientWidth"), 'no clipping at ' + width);
  }
  await reloads(() => tap('#town-list li:last-child .town-open'));
  const north = await read('roadwright.active');
  expect(JSON.parse(await read(north)).game === file.game, 'import preserves the exact game bytes');
  await reloads(() => send('Page.reload'));
  await open();
  assert.equal(await evaluate("document.querySelector('#town-name').value"), 'North');
  assert.deepEqual(await names(), ['East', 'West']);
  expect(JSON.parse(await read(north)).game !== file.game, 'reload saves the elapsed time in North');
  await go('?seed=42');
  const kept = await saved();
  await key('`', 'Backquote');
  await preview(18);
  assert.match(await text('#town-preview'), /unsaved/);
  assert.equal(await evaluate('document.activeElement.id'), 'town-cancel');
  await tap('#town-cancel');
  assert.equal(await saved(), kept);
  await open();
  await tap('#town-list .town-open');
  await tap('#town-cancel');
  assert.equal(await saved(), kept);
  await setName('River');
  // Simulate room for the save itself but none for the active key.
  await failActivation('#town-save');
  assert.equal(await saved(), kept);
  expect(await evaluate('location.search === "?seed=42"'), 'failed adoption keeps the link');
  await tap('#town-save');
  expect(await until('location.search === ""', 3000), 'saving the linked map gives it a new slot');
  assert.deepEqual(await names(), ['East', 'North', 'West']);
  await reloads(() => tap('#town-list li:last-child .town-open'));
  expect((await text('#glance-people')).includes('15'), 'the original still has its people');
  await open();
  assert.deepEqual(await names(), ['East', 'North', 'River']);
  // A stale dialog cannot delete a town that has changed in another tab.
  await tap('#town-list .town-remove');
  await run("const east = (await get(towns.getAll())).find(s => s.name === 'East'); towns.put({...east, revision: 'changed'})");
  await tap('#town-confirm');
  expect(await until("document.querySelector('#town-status').textContent.includes('changed')", 3000), 'changed save survives removal');
  await tap('#town-cancel');
  assert(await until("!document.querySelector('#town-saves').hidden", 3000));
  assert.deepEqual(await names(), ['East', 'North', 'River']);
  await tap('#town-copy');
  await setName('With full local storage');
  await evaluate(`for (const size of [65536, 1024, 16]) { try { for (;;) localStorage.setItem('fill' + localStorage.length, 'x'.repeat(size)); } catch {} }`);
  await tap('#town-save');
  assert(await until("document.querySelector('#town-status').textContent.includes('Saved')"));
  assert.deepEqual(await names(), ['East', 'North', 'River', 'With full local storage']);
  await evaluate("Object.keys(localStorage).filter(key => key.startsWith('fill')).forEach(key => localStorage.removeItem(key))");
  await tap('#town-list li:last-child .town-remove');
  await tap('#town-confirm');
  assert(await until("document.querySelectorAll('#town-list li').length === 3"));
  await tap('#town-list .town-remove');
  await tap('#town-cancel');
  assert(await until("!document.querySelector('#town-saves').hidden", 3000));
  assert.deepEqual(await names(), ['East', 'North', 'River']);
  await tap('#town-list .town-remove');
  await tap('#town-confirm');
  assert.deepEqual(await names(), ['North', 'River']);
  for (const type of ['keyDown', 'keyUp']) {
    await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  }
  expect(await until("!document.querySelector('#library').open && document.activeElement.id === 'towns'", 2000),
    'escape closes the library and returns focus');
  await go('?seed=1');
  await run(`meta.put('${north}', 'active')`);
  await evaluate(`localStorage.setItem('${north}.opening', '1')`);
  await go();
  expect(await shown('#keep-retry'), 'crash marker on a named save prompts recovery');
  await open();
  await tap('#town-list li:last-child .town-open');
  await reloads(() => tap('#town-confirm'));
  expect(!(await shown('#keep-retry')), 'the other save opens without a crash warning');
  expect(await evaluate(`localStorage['${north}.opening'] === '1'`), 'the named save still has its crash marker');
  await go('?seed=2');
  await evaluate("IDBObjectStore.prototype.getAll = () => { throw new DOMException('Denied', 'SecurityError') }");
  await open();
  expect((await text('#town-status')).includes('unavailable') && await shown('#town-export'),
    'blocked storage still allows export');
}
