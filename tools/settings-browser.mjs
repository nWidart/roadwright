// Run with node tools/browser-check.mjs <empty folder> settings.
export async function checkSettings({ wait, send, evaluate, expect, shot, text, key, tap, press, toolInHand, reloads }) {
  const bind = action => '[data-bind="' + action + '"]';
  const open = () => evaluate('document.querySelector("#settings").open');
  const special = async (key, windowsVirtualKeyCode) => {
    for (const type of ['keyDown', 'keyUp']) {
      const text = type === 'keyDown' && key === 'Enter' ? '\r' : '';
      await send('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode, text });
    }
  };
  const escape = () => special('Escape', 27);
  await tap('#overlay-button');
  await tap('#settings-button');
  expect(await open(), 'open settings');
  await press('#pin-help');
  await press('#settings-mute');
  await evaluate("const scale = document.querySelector('#ui-scale'); scale.value='1.1'; scale.dispatchEvent(new Event('change')); scale.focus()");
  await key('r', 'KeyR');
  expect(await toolInHand() === 'look', 'a key on a select stays in the dialog');
  for (const width of [821, 1024, 1280, 1440]) {
    const height = width === 1024 ? 768 : 850;
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    expect(await evaluate(`document.querySelector('#time').getBoundingClientRect().right <
      document.querySelector('#overlays').getBoundingClientRect().left`), 'settings clear of clock at ' + width);
    expect(await evaluate(`[...document.querySelectorAll('#settings, #settings *')].every(e => e.scrollWidth <= e.clientWidth + 1)`), 'no horizontal overflow at ' + width);
    expect(await evaluate(`['#settings', '#key-groups'].every(s => {
      const e = document.querySelector(s);
      return e.scrollHeight <= e.clientHeight + 1;
    })`), 'all shortcuts fit at ' + width);
    expect(await evaluate(`['towns', 'settings-button', 'reference-button', 'sandbox-button', 'scenario-button', 'overlay-button'].every(id => {
      const r = document.getElementById(id).getBoundingClientRect();
      return r.width > 0 && r.left > document.querySelector('#time').getBoundingClientRect().right && r.right <= innerWidth;
    })`), 'all desktop actions clear the clock at ' + width);
    await shot('settings-' + width);
  }
  await tap(bind('road'));
  await key('1', 'Digit1');
  expect(await evaluate("document.querySelector('#key-status').hasAttribute('data-error')"), 'reject a fixed key');
  await key('b', 'KeyB');
  expect((await text('#key-status')).includes('Build'), 'name the conflict');
  await shot('conflict');
  await escape();
  expect(await open() && await text(bind('road') + ' kbd') === 'R', 'cancel leaves both keys alone');
  await special('Enter', 13);
  expect(await evaluate("document.activeElement.ariaPressed === 'true'"), 'Enter starts capture');
  await special('Tab', 9);
  expect(await evaluate(`document.activeElement.dataset.bind === 'build' && !document.querySelector('#key-groups [aria-pressed=true]')`), 'Tab leaves capture');
  await evaluate(`document.querySelector('${bind('road')}').focus()`);
  await special('Enter', 13);
  await key('q', 'KeyQ');
  await tap(bind('reshape'));
  await key('r', 'KeyR');
  await tap(bind('watch'));
  await key('z', 'KeyZ');
  await escape();
  expect(!await open() && await evaluate("document.activeElement.id === 'settings-button'"), 'close returns focus');
  const roadLabels = () => evaluate(`['button[data-tool=road]', 'input[name=road-group]'].every(s => {
    const e = document.querySelector(s);
    return e.getAttribute('aria-keyshortcuts') === 'Q' && e.closest('[data-key]').dataset.key === 'Q';
  }) && document.querySelector('button[data-tool=road] kbd').textContent === 'Q'`);
  expect(await roadLabels() && (await text('#help')).includes('Q to draw'), 'current hints and accessibility labels');
  await reloads(() => send('Page.reload'));
  expect(await roadLabels(), 'remapping survives a reload');
  await tap('#reference-button');
  expect(await evaluate(`[...document.querySelectorAll('#reference-results li')].some(item =>
    item.querySelector('strong').textContent === 'Watch traffic' && item.querySelector('kbd')?.textContent === 'Z')`),
    'Help shows the remapped Watch key');
  await tap('#reference-close');
  expect(await evaluate(`document.querySelector('#ui-scale').value === '1.1' && document.querySelector('#pin-help').checked &&
    document.querySelector('#settings-mute').checked && document.querySelector('#mute').ariaPressed === 'true'`), 'preferences survive a reload');
  await evaluate(`const editor = document.createElement('textarea'); document.body.append(editor); editor.focus()`);
  await key('q', 'KeyQ');
  expect(await toolInHand() === 'look', 'typing a remapped key stays in an editor');
  await evaluate('editor.remove()');
  await key('k', 'KeyK');
  expect(await toolInHand() === 'look', 'old key has no effect');
  await key('q', 'KeyQ');
  expect(await toolInHand() === 'road' && (await text('#help')).includes('Q again'), 'new road key and hint');
  await shot('remapped');
  await key('r', 'KeyR');
  expect(await evaluate(`document.querySelector('input[value=reshape]').checked &&
    document.querySelector('input[value=reshape]').getAttribute('aria-keyshortcuts') === 'R'`), 'reuse a key for a road mode');
  await key('z', 'KeyZ', 2);
  expect(!await evaluate("document.body.hasAttribute('data-watch')"), 'Ctrl Z stays undo');
  await key('z', 'KeyZ');
  expect(await evaluate("document.body.hasAttribute('data-watch')"), 'remapped watch starts');
  await key('z', 'KeyZ');
  expect(!await evaluate("document.body.hasAttribute('data-watch')"), 'remapped watch ends');
  await key('t', 'KeyT');
  expect(await evaluate("document.querySelector('#tiles-button').ariaPressed === 'true'"), 'advertised tiles shortcut');
  await press('#pause');
  await key('m', 'KeyM');
  await tap('#settings-button');
  expect(!await evaluate("document.querySelector('#settings-mute').checked"), 'keyboard mute updates settings');
  await tap('#reset-keys');
  expect(await evaluate("document.querySelector('#pin-help').checked && document.querySelector('#ui-scale').value === '1.1'"), 'only shortcuts reset');
  await tap('#settings-close');
  expect(await evaluate("document.querySelector('#pause').ariaPressed === 'true'"), 'settings preserve manual pause');
  await reloads(() => send('Page.reload'));
  await key('r', 'KeyR');
  expect(await toolInHand() === 'road' && await text('button[data-tool=road] kbd') === 'R', 'reset persists');

  await wait(400);
  // Chrome's output stays muted. Count the samples the game actually starts.
  await evaluate(`
    window.cues = [];
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      cues.push(this.buffer);
      return start.apply(this, args);
    };
  `);
  if (!await evaluate("document.querySelector('#pause').ariaPressed === 'true'")) await press('#pause');
  await wait(100);
  await evaluate('cues.length = 0');
  await press('input[name=speed][value="4"]');
  expect(await evaluate('cues.length === 1'), 'choosing a speed while paused gives one cue');
  await evaluate('cues.length = 0');
  await key('Escape', 'Escape');
  expect(await evaluate('cues.length === 1'), 'putting the road tool down gives one cue');
  await wait(100);
  await key('Escape', 'Escape');
  expect(await evaluate('cues.length === 1'), 'Escape with nothing to cancel stays quiet');
  await key('r', 'KeyR');
  await tap('canvas');
  await wait(150);
  await evaluate('window.putDown = cues[0]; cues.length = 0');
  await key('Escape', 'Escape');
  expect(await toolInHand() === 'road' && await evaluate('cues.length === 1 && cues[0] === putDown'),
    'cancelling a road gives the same cue and keeps the tool');
}
