import { PHONE, NARROW } from './browser.mjs';

// Lay each interchange in the same clearing, then take it away in one step.
export async function checkInterchanges({
  key, commandOnce, move, click, drag, focus, announced, chips, size, shot, expect, text, evaluate,
}) {
  await key('i', 'KeyI');
  await key('6', 'Digit6');
  expect((await announced()).includes('Unlocks at City Level 5'), 'motorway layouts start locked');
  await commandOnce('unlock');
  await commandOnce('free on');
  await focus(370, 390, -380);
  for (const [i, name] of ['Diamond', 'Cloverleaf', 'Partial cloverleaf', 'Trumpet'].entries()) {
    const digit = String(i + 6);
    await key(digit, 'Digit' + digit);
    expect((await text('#caption')).startsWith(name), digit + ' selects ' + name);
    await move(370, 390);
    const note = await chips();
    expect(note.includes(name) && !note.includes('REFUSED'), name + ' preview ' + note);
    const offset = await evaluate("Math.abs(document.querySelector('#note').getBoundingClientRect().left - innerWidth/2)");
    expect(offset > 180, 'keep the label clear of the ramps on desktop');
    await shot('layout-' + digit + '-preview');
    if (name === 'Trumpet') await drag([[370, 390], [470, 450]]);
    else await click(370, 390);
    expect((await announced()).includes(name + ' built'), name + ' builds');
    await key('v', 'KeyV');
    await shot('layout-' + digit + '-built');
    await key('z', 'KeyZ', 2);
    expect(await evaluate("document.querySelector('#undo').ariaDisabled === 'true'"), name + ' takes one undo');
    await key('i', 'KeyI');
  }
  // Extend a real motorway, then undo just the interchange.
  await key('r', 'KeyR');
  await key('r', 'KeyR');
  await key('r', 'KeyR');
  await key('2', 'Digit2');
  await click(65, 390, 8);
  await click(675, 390, 8);
  await key('i', 'KeyI');
  await key('6', 'Digit6');
  await move(175, 390);
  expect((await chips()).includes('240 m'), 'explain why the crossing is too close to the end');
  await move(370, 390);
  expect((await chips()).includes('On motorway'), 'snap to the carriageway');
  await shot('layout-snapped');
  await click(370, 390);
  expect((await announced()).includes('Diamond built'), 'join the existing motorway');
  await key('z', 'KeyZ', 2);
  await move(370, 390);
  expect((await chips()).includes('On motorway'), 'undo leaves the motorway ready to use');
  await key('z', 'KeyZ', 2);
  for (const screen of [PHONE, NARROW]) {
    await size(screen);
    await key('9', 'Digit9');
    await shot('layout-' + screen.name);
    expect(await evaluate(`(() => {
      const tiles = [...document.querySelectorAll('#layout-items label')].map(tile => tile.getBoundingClientRect());
      return tiles.every(r => r.left >= 0 && r.right <= innerWidth) &&
        tiles[4].top === tiles[0].top && tiles[5].top > tiles[4].top && tiles[8].top === tiles[5].top;
    })()`), 'all layouts fit in two rows on ' + screen.name);
  }
}
