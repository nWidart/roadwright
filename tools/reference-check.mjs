// Start with the guide dismissed and a road in hand.
export async function checkReference({ send, evaluate, expect, shot, until, press, key, shown }) {
  const focused = selector => evaluate(`document.activeElement.matches('${selector}')`);
  const results = () => evaluate(`[...document.querySelectorAll('#reference-results li strong')].map(e => e.textContent)`);
  const type = async text => {
    await evaluate("document.querySelector('#reference-search').select()");
    await send('Input.insertText', { text });
  };
  const stroke = async (key, windowsVirtualKeyCode, modifiers = 0) => {
    for (const type of ['keyDown', 'keyUp']) {
      const text = key === 'Enter' && type === 'keyDown' ? '\r' : undefined;
      await send('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode, text, modifiers });
    }
  };

  // Wear out the road hint so opening Help can't silently reset it.
  for (let use = 0; use < 3; use++) {
    await key('v', 'KeyV');
    await key('r', 'KeyR');
  }
  expect(!(await shown('#help')), 'the road hint has faded');
  await evaluate("document.querySelector('#reference-button').focus()");
  await stroke('Enter', 13);
  expect(await focused('#reference-search'), 'keyboard opens Help in search');
  await shot('reference');
  await type('  LaNe   slip ');
  expect((await results()).join() === 'Slip lane', 'matches words in any order and ignores case');
  await type('traffic overlays');
  const overlays = await evaluate(`[...document.querySelectorAll('input[name=overlay]:not([value=none])')].map(e => e.parentElement.textContent.trim())`);
  const names = await results();
  expect(overlays.every(name => names.includes(name)), 'each traffic overlay has an explanation');
  await stroke('ArrowDown', 40);
  expect(await focused('#reference-results li:first-child'), 'down enters the results');
  await stroke('ArrowDown', 40);
  expect(await focused('#reference-results li:nth-child(2)'), 'down moves to the next result');
  await stroke('End', 35);
  expect(await focused('#reference-results li:last-child'), 'End reaches the last result');
  await shot('reference-overlays');
  await stroke('Tab', 9, 8);
  expect(await focused('#reference-search'), 'Shift+Tab goes straight back to search');
  await stroke('Tab', 9);
  expect(await focused('#reference-results li:last-child'), 'Tab returns to the current result');
  await stroke('Home', 36);
  expect(await focused('#reference-results li:first-child'), 'Home returns to the first result');
  await stroke('ArrowDown', 40);
  await stroke('ArrowUp', 38);
  await stroke('ArrowUp', 38);
  expect(await focused('#reference-search'), 'up from the first result returns to search');
  await type('zzzz');
  expect(!(await results()).length && await shown('#reference-empty'), 'no matches shows recovery instructions');
  expect(!(await shown('#reference-browse')), 'empty search hides navigation instructions');
  await shot('reference-empty');
  await type('alt');
  expect((await results()).includes('Temporary snap'), 'search recovers and finds modifiers');
  await type('advanced roads');
  expect((await results()).join() === 'Grid,Parallel,Upgrade,Add lane,Reshape', 'advanced road operations are grouped together');
  await shot('reference-roads');
  await key('b', 'KeyB');
  await key('?', 'Slash', 8);
  await stroke('Escape', 27);
  expect(!(await shown('#reference')) && await focused('#reference-button'), 'Escape closes Help and restores focus');
  expect(await shown('#road-curve-bar') && !(await shown('#guide')) && !(await shown('#help')),
    'search and Escape leave the tool, guide and hints alone');

  // Change the shortcut labels between opens, just as a remap would.
  const mode = '#road-modes label:has(input[value=reshape])';
  const original = await evaluate(`document.querySelector('${mode}').dataset.key`);
  await evaluate(`document.querySelector('${mode}').dataset.key = 'Q'`);
  await press('#reference-button');
  expect(await evaluate("document.querySelector('#reference-search').value === ''"), 'Help reopens with a fresh search');
  await type('q');
  expect((await results()).join() === 'Reshape' && await evaluate("document.querySelector('#reference-results kbd')?.textContent === 'Q'"),
    'search and key labels follow the current shortcut');
  await shot('reference-key');
  await press('#reference-close');
  expect(!(await shown('#reference')) && await focused('#reference-button'), 'Close gives focus back to Help');
  await evaluate(`document.querySelector('${mode}').dataset.key = ${JSON.stringify(original)}`);
  await key('?', 'Slash', 8);
  expect(await until("!document.querySelector('#guide').hidden", 3000) && await shown('#help'),
    '? still restores the guide and the road hint');
  await press('#guide-close');
}

export async function checkReferenceWidth({ evaluate, expect, shot, press }, width) {
  expect(await evaluate(`(() => {
    const help = document.querySelector('#reference-button');
    const r = help.getBoundingClientRect();
    return r.left > document.querySelector('#time').getBoundingClientRect().right &&
      help.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
  })()`), 'Help is reachable at ' + width);
  await press('#reference-button');
  expect(await evaluate(`(() => {
    const dialog = document.querySelector('#reference');
    const r = dialog.getBoundingClientRect();
    const list = document.querySelector('#reference-results');
    return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight &&
      list.clientWidth === list.scrollWidth && list.clientHeight > 0;
  })()`), 'reference fits at ' + width);
  await shot('reference-' + width);
  await press('#reference-close');
}
