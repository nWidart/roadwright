// The first hamlet, opened afresh with free build on and everything
// unlocked, and helpers that draw on it with the mouse, close up. Shared by
// the parts of the browser check that look at roads drawn there.

/** Opens the first hamlet, with the helpers of the browser check. */
export async function openHamlet({ send, evaluate, key, mouse, wait, port }) {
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
  return { camera, tileX, tileY, at, move, click, zoomTo, tool, road };
}
