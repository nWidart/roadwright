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
    if (name === 'Diamond') {
      // Only the street end takes lights. The motorway end keeps its yield sign.
      await key('j', 'KeyJ');
      await key('2', 'Digit2');
      await move(370, 470);
      expect((await chips()).includes('Put up traffic lights'), 'the street can have lights');
      await move(520, 399);
      const lights = await chips();
      expect(lights.includes('street end'), 'explain the motorway lights rule ' + lights);
      await shot('motorway-lights');
      await key('3', 'Digit3');
      await move(500, 399);
      const sign = await chips();
      expect(sign.includes('Joining traffic yields'), 'explain motorway priority ' + sign);
      await click(500, 399);
      expect((await announced()).includes('Joining traffic yields'), 'refuse a stop sign');
      await shot('motorway-stop');
      await key('v', 'KeyV');
    }
    await key('z', 'KeyZ', 2);
    expect(await evaluate("document.querySelector('#undo').ariaDisabled === 'true'"), name + ' takes one undo');
    await key('i', 'KeyI');
  }
  // Extend a real motorway, then undo just the interchange.
  await key('r', 'KeyR');
  await key('r', 'KeyR');
  await key('r', 'KeyR');
  await key('5', 'Digit5');
  expect(await evaluate(`document.querySelector('#road-groups input:checked').parentElement.dataset.name === 'Highways'
    && document.querySelector('#highway-direction input:checked').value === '2'
    && document.querySelector('#flip').hidden`), 'highways draw both ways by default');

  await click(65, 390, 'Shift');
  await move(675, 390);
  expect((await chips()).includes('3+3'), 'preview three lanes each way');
  await shot('highway-preview');
  await click(675, 390, 'Shift');
  expect((await announced()).includes('Road built'), 'draw the pair in one stroke');
  await key('i', 'KeyI');
  await key('6', 'Digit6');
  await move(175, 390);
  expect((await chips()).includes('240 m'), 'explain why the crossing is too close to the end');
  await move(370, 390);
  expect((await chips()).includes('On highway'), 'snap to the carriageway');
  await shot('layout-snapped');
  await click(370, 390);
  expect((await announced()).includes('Diamond built'), 'join the existing motorway');
  await key('r', 'KeyR');
  await key('2', 'Digit2');
  await move(675, 399);
  expect((await chips()).includes('Extend both'), 'either end of the pair continues both roads');
  await click(675, 399);
  await move(810, 435);
  expect((await chips()).includes('2+2'), 'extend a three-lane motorway with a two-lane expressway');
  await shot('highway-extension');
  await click(810, 435);
  expect((await announced()).includes('Road built'), 'both sides extend');
  await key('Escape', 'Escape');
  await key('z', 'KeyZ', 2);
  await shot('highway-built');
  await key('i', 'KeyI');
  await key('z', 'KeyZ', 2);
  await move(370, 390);
  expect((await chips()).includes('On highway'), 'undo leaves the motorway ready to use');
  await key('z', 'KeyZ', 2);
  for (const screen of [PHONE, NARROW]) {
    await size(screen);
    await key('r', 'KeyR');
    await key('3', 'Digit3');
    await shot('highways-' + screen.name);
    expect(await evaluate(`['road', 'layout'].every(tool => {
      const r = document.querySelector('#tools [data-tool=' + tool + ']').getBoundingClientRect();
      return r.left >= 0 && r.right <= innerWidth;
    })`), 'Road and Layouts are in reach on ' + screen.name);
    expect(await evaluate(`[...document.querySelectorAll('#road-options label:not([hidden]), #highway-direction label')]
      .every(tile => {const r = tile.getBoundingClientRect();return r.width > 0 && r.left >= 0 && r.right <= innerWidth;})`),
      'highway choices fit on ' + screen.name);
    await key('i', 'KeyI');
    await key('9', 'Digit9');
    await shot('layout-' + screen.name);
    expect(await evaluate(`(() => {
      const tiles = [...document.querySelectorAll('#layout-items label')].map(tile => tile.getBoundingClientRect());
      return tiles.every(r => r.left >= 0 && r.right <= innerWidth) &&
        tiles[4].top === tiles[0].top && tiles[5].top > tiles[4].top && tiles[8].top === tiles[5].top;
    })()`), 'all layouts fit in two rows on ' + screen.name);
  }
}
