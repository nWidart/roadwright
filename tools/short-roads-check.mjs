// The part of the browser check that looks at short roads: a link of a
// few metres from the end of a street into a roundabout, and a bend next
// to a junction made an avenue. Each is drawn with the mouse on the first
// hamlet, with free build on, and looked at close up.

/** Checks short roads, with the helpers of the browser check. */
export async function checkShortRoads({ send, evaluate, expect, shot, key, mouse, chips, wait, port }) {
  await send('Page.navigate', { url: `http://localhost:${port}/?map=hamlet` });
  await wait(1500);
  await evaluate(`localStorage.clear(); localStorage.setItem('roadwright-muted', '1')`);
  await send('Page.navigate', { url: `http://localhost:${port}/?map=hamlet` });
  await wait(3000);

  // The camera as the page fits it to a map with no roads: round the
  // first tile, between the cards at the top and the bars at the bottom.
  const [width, height] = [await evaluate('innerWidth'), await evaluate('innerHeight')];
  const top = await evaluate(`[...document.querySelectorAll('#top .card')]
    .map((card) => card.getBoundingClientRect())
    .filter((box) => box.width > 0 && box.left <= innerWidth / 2 && box.right >= innerWidth / 2)
    .reduce((top, box) => Math.max(top, box.bottom), 70)`);
  const room = Math.max(120, height - top - 150);
  const [tileX, tileY, half] = [220, 480, 1040 * 0.42];
  const camera = { zoom: Math.min(width / (2 * half + 200), room / (2 * half + 200)) };
  camera.x = width / 2 - camera.zoom * tileX;
  camera.y = top + room / 2 - camera.zoom * tileY;
  const at = (x, y) => ({ x: camera.x + x * camera.zoom, y: camera.y + y * camera.zoom });
  const move = async (x, y) => {
    await mouse('mouseMoved', at(x, y), { button: 'none' });
    await wait(150);
  };
  const click = async (x, y) => {
    await move(x, y);
    await mouse('mousePressed', at(x, y), { buttons: 1 });
    await mouse('mouseReleased', at(x, y));
    await wait(300);
  };
  /** Turns the wheel at a place on the map, which stays where it is. */
  const zoomAt = async (x, y, deltaY) => {
    const place = at(x, y);
    await send('Input.dispatchMouseEvent', { type: 'mouseWheel', ...place, deltaX: 0, deltaY });
    camera.zoom = Math.min(40, Math.max(0.2, camera.zoom * Math.exp(-deltaY * 0.0015)));
    camera.x = place.x - x * camera.zoom;
    camera.y = place.y - y * camera.zoom;
    await wait(400);
  };
  /** Zooms to `zoom` px a metre at a place on the map. */
  const zoomTo = (x, y, zoom) => zoomAt(x, y, -Math.log(zoom / camera.zoom) / 0.0015);
  const command = async (line) => {
    await key('`', 'Backquote');
    await send('Input.insertText', { text: line });
    await key('Enter', 'Enter');
    await wait(300);
    await key('`', 'Backquote');
  };
  const tool = () => evaluate(`document.querySelector('canvas').dataset.tool`);
  /** Draws a road through `points` with the road tool, and stops drawing
   *  if it did not stop by itself on joining a road. */
  const road = async (points) => {
    if ((await tool()) !== 'road') await key('r', 'KeyR');
    for (const [x, y] of points) await click(x, y);
    if ((await evaluate(`document.querySelector('#help').textContent`)).includes('carry on')) {
      await key('Escape', 'Escape');
    }
  };
  await command('free on');
  await command('unlock');

  // A crossroads of streets made a roundabout, with a ring 25 m from its
  // middle, and a street from the south-east that stops as near the ring
  // as it may, 7 m off. A road that long was too short before.
  const out = [Math.SQRT1_2, Math.SQRT1_2];
  const [cx, cy] = [tileX - 26 * out[0], tileY - 26 * out[1]];
  const away = (metres) => [cx + out[0] * metres, cy + out[1] * metres];
  const start = camera.zoom;
  await zoomTo(tileX, tileY, 2);
  await road([[cx - 50, cy], [cx + 50, cy]]);
  await road([[cx, cy - 50], [cx, cy + 50]]);
  await key('j', 'KeyJ');
  await move(cx, cy);
  if (!(await chips()).includes('Roundabout here')) await key('j', 'KeyJ');
  await move(cx, cy);
  console.log('roundabout:', await chips());
  await click(cx, cy);
  // Closer, the pointer reaches less far than the gap.
  await zoomTo(...away(36), 7);
  await road([away(45), away(32)]);
  if ((await tool()) !== 'road') await key('r', 'KeyR');
  await click(...away(32));
  await move(...away(25));
  const link = await chips();
  console.log('link      :', link);
  const metres = Number(link.match(/\[(\d+) m\]/)?.[1]);
  expect(!link.startsWith('REFUSED') && metres < 12, 'a road a few metres long into a roundabout can be built');
  await shot('short-1-link-preview');
  await click(...away(25));
  await key('Escape', 'Escape');
  await zoomTo(...away(36), 5);
  await move(...away(40));
  await shot('short-2-link-built');
  await zoomTo(tileX, tileY, start);

  // A street east that bends round to the south through a corner of 19 m,
  // with a street from the north joining it where the bend starts. The
  // bend made an avenue.
  const [bx, by] = [tileX + 120, tileY];
  await zoomTo(bx, by, 4);
  await road([[bx - 40, by], [bx, by]]);
  await road([[bx, by], [bx + 12.1, by + 12.1], [bx + 12.1, by + 25]]);
  await road([[bx, by - 40], [bx, by]]);
  await zoomTo(bx, by, 8);
  if ((await tool()) !== 'road') await key('r', 'KeyR');
  await key('u', 'KeyU');
  await key('2', 'Digit2');
  await move(bx + 8.6, by + 3.5);
  const wider = await chips();
  console.log('avenue    :', wider);
  expect(/1 road/.test(wider) && !wider.startsWith('REFUSED'), 'a bend of 19 m next to a junction can be made an avenue');
  await shot('short-3-avenue-preview');
  await click(bx + 8.6, by + 3.5);
  await move(bx + 30, by - 20);
  await shot('short-4-avenue-built');
}
