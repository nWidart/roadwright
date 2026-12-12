// Follow the game's camera so a test can point at a place in metres.
export function hamletMap(page, game) {
  const { cdp, wheelAt } = game;
  const pointer = page.mouse;
  // The camera, kept in step with the page: fitted at first, then zoomed.
  // A new game has no roads, so `fitMap` in `camera.ts` frames the starting
  // tile of the hamlet, `Tiles::around` in `maps::hamlet`, out to 0.42 of
  // its size each way from its middle.
  const { width, height } = page.viewportSize();
  const room = Math.max(120, height - 70 - 150);
  const TILE = { x: 220, y: 480, size: 1040 };
  const half = 0.42 * TILE.size;
  const [left, top, right, bottom] = [TILE.x - half, TILE.y - half, TILE.x + half, TILE.y + half];
  const camera = { zoom: Math.min(width / (right - left + 200), room / (bottom - top + 200)) };
  camera.x = width / 2 - camera.zoom * (left + right) / 2;
  camera.y = 70 + room / 2 - camera.zoom * (top + bottom) / 2;
  const at = (x, y) => ({ x: camera.x + x * camera.zoom, y: camera.y + y * camera.zoom });
  const [ALT, SHIFT] = ['Alt', 'Shift'];
  const mapPointer = async (x, y, modifier, click) => {
    const place = at(x, y);
    if (modifier) await page.keyboard.down(modifier);
    if (click) await pointer.click(place.x, place.y);
    else await pointer.move(place.x, place.y);
    if (modifier) await page.keyboard.up(modifier);
  };
  const move = (x, y, modifier) => mapPointer(x, y, modifier, false);
  const click = (x, y, modifier) => mapPointer(x, y, modifier, true);
  /** Fingers down at `points` on the map, or lifted with none. */
  const touch = (type, points) =>
    cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ ...at(x, y), id })) });
  const zoomAt = async (x, y, deltaY) => {
    const place = at(x, y);
    await wheelAt(place, deltaY);
    camera.zoom = Math.min(40, Math.max(0.2, camera.zoom * Math.exp(-deltaY * 0.0015)));
    camera.x = place.x - x * camera.zoom;
    camera.y = place.y - y * camera.zoom;
  };
  /** Moves the map with the right button, from one place in the window to
   *  another, and the camera with it. */
  const rightDrag = async (from, to) => {
    await game.rightDrag(from, to);
    camera.x += to.x - from.x;
    camera.y += to.y - from.y;
  };
  /** Zooms about a place on the map, which must be in the window, and
   *  drags it to the middle of the window. */
  const focus = async (x, y, deltaY) => {
    await zoomAt(x, y, deltaY);
    await rightDrag(at(x, y), { x: width / 2, y: 70 + room / 2 - 30 });
  };

  const hold = async (points) => {
    await move(...points[0]);
    await pointer.down();
    for (const point of points.slice(1)) await move(...point);
  };
  const drag = async points => {
    await hold(points);
    await pointer.up();
  };

  /** Lays out a grid with the Grid mode of the road tool: a click on its
   *  corner, a click at the end of its first side, and the pointer to how
   *  far it reaches across, clicked too if `build`. */
  const grid = async (corner, side, across, build = true) => {
    await click(...corner);
    await click(...side);
    await move(...across);
    if (build) await click(...across);
  };
  // The camera most of the check works at. It works between 60 m west and
  // 600 m east, and from 335 m to 720 m south: that is put to the right of
  // the cards at the top left and above the bars of the tools at the
  // bottom.
  const FRAME = { zoom: 0.9, x: 400 + 60 * 0.9, y: 90 - 335 * 0.9 };
  /** Zooms about the place in the middle of the window to the zoom of
   *  `FRAME`, and drags the map to where `FRAME` has it. */
  const frame = async () => {
    const [x, y] = [(width / 2 - camera.x) / camera.zoom, (300 - camera.y) / camera.zoom];
    await zoomAt(x, y, Math.log(camera.zoom / FRAME.zoom) / 0.0015);
    await rightDrag(at(x, y), { x: FRAME.x + x * FRAME.zoom, y: FRAME.y + y * FRAME.zoom });
  };
  const middle = { x: width / 2, y: 330 };
  let away = null;
  const closeUp = async (x, y, deltaY = -600) => {
    if (deltaY < 0) {
      away = at(x, y);
      await rightDrag(away, middle);
    }
    await zoomAt(x, y, deltaY);
    if (deltaY > 0) await rightDrag(middle, away);
  };

  return { closeUp, hold, grid, frame, camera, click, move, drag, focus, at, touch, zoomAt, rightDrag, width, height, room, TILE, ALT, SHIFT };
}
