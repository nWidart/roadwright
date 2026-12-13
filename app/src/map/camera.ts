import { Application, Container } from 'pixi.js';
import { Sim } from '../pkg/sim_wasm.js';
import { find } from '../dom';
import { ringReach } from './lost-time';
import { type Camera } from '../towns/keep';
import { desktop } from '../desktop';

/** Country shown round the roads when the map is fitted to the window, m. */
const MARGIN = 100;
/** Height of the strips at the top and the bottom of the window that the
 *  controls cover at least, px. */
const TOP_ROOM = 70;
export const BOTTOM_ROOM = 150;
/** Zoom limits, in pixels per metre. */
const MIN_ZOOM = 0.2;
const MAX_ZOOM = 40;

/** How near the camera comes, pixels per metre, to show a place it moves to. */
const CLOSE_UP = 3;

/** How far the pin of a letter reaches to each side of its place, px. */
export const PIN_REACH = 20;

export interface Bounds { left: number; top: number; right: number; bottom: number }

export type View = ReturnType<typeof setupCamera>;

export function setupCamera(
  app: Application, map: Container, sim: Sim, bounds: () => Bounds,
  scenario: boolean, saved: Camera | null | undefined,
  showPreview: () => void, setFollowing: (on: boolean) => void,
) {
  // Camera. The map stays fitted to the window until the user moves it.
  let cameraMoved = false;
  let minZoom = MIN_ZOOM;

  /** The height of the window between the cards along the top and the bars
   *  at the bottom, px, and the middle of it. The cards that reach over the
   *  middle, or within `reach` px of it, count: in a narrow window they
   *  stack down it. */
  function viewMiddle(reach = 0): { x: number; y: number; height: number } {
    const x = app.screen.width / 2;
    // On small screens the bus planner is a bottom sheet.
    const sheet = find('#bus-panel');
    const bottom = !desktop.matches && !sheet.hidden
      ? sheet.getBoundingClientRect().top : app.screen.height - BOTTOM_ROOM;
    const top = [...document.querySelectorAll('#top .card:not(#bus-panel)')]
      .map((card) => card.getBoundingClientRect())
      .filter((box) => box.width > 0 && box.left <= x + reach && box.right >= x - reach)
      .reduce((top, box) => Math.max(top, box.bottom), TOP_ROOM);
    const height = Math.max(120, bottom - top);
    return { x, y: top + height / 2, height };
  }

  function fitMap() {
    let { left: l, top: t, right: r, bottom: b } = bounds();
    if (l > r) {
      // No roads yet on a fresh map: frame the unlocked starting tile.
      const info = sim.tile_info();
      const ox = info[1] ?? 220;
      const oy = info[2] ?? 480;
      const half = (info[3] ?? 1040) * 0.42;
      [l, t, r, b] = [ox - half, oy - half, ox + half, oy + half];
    }
    const middle = viewMiddle();
    // Keep the western district clear of the mission card.
    const inset = scenario && desktop.matches ? 350 : 0;
    const zoom = Math.min(
      (app.screen.width - inset) / (r - l + 2 * MARGIN),
      middle.height / (b - t + 2 * MARGIN),
    );
    // A large city can need a wider view than the usual zoom limit.
    minZoom = Math.min(MIN_ZOOM, zoom);
    if (cameraMoved) return;
    map.scale.set(zoom);
    map.position.set(middle.x + inset / 2 - (zoom * (l + r)) / 2, middle.y - (zoom * (t + b)) / 2);
  }

  /** Where the camera is, to keep with the town: null while the map is
   *  fitted to the window. */
  function camera(): Camera | null {
    if (!cameraMoved) return null;
    const [x, y] = toMap({ x: app.screen.width / 2, y: app.screen.height / 2 });
    return { x, y, zoom: map.scale.x };
  }

  function toMap(point: { x: number; y: number }): [number, number] {
    return [(point.x - map.x) / map.scale.x, (point.y - map.y) / map.scale.y];
  }

  /** Zooms to `zoom` pixels per metre, as near as the limits allow, and puts
   *  the place on the map that was at `from` in the window at `to`. */
  function moveCamera(from: { x: number; y: number }, to: { x: number; y: number }, zoom: number) {
    const [x, y] = toMap(from);
    zoom = Math.min(MAX_ZOOM, Math.max(minZoom, zoom));
    map.scale.set(zoom);
    map.position.set(to.x - x * zoom, to.y - y * zoom);
    cameraMoved = true;
    showPreview();
  }

  /** Slides the map `x`, `y` pixels across the window. */
  function panCamera(x: number, y: number) {
    setFollowing(false);
    map.x += x;
    map.y += y;
    cameraMoved = true;
  }

  /** Puts the point `x`, `y` on the map in the middle of the window, between
   *  the bars, and zooms in to it if the map is far out. What is shown there
   *  reaches `reach` px to each side: a ring, unless told. */
  function centreOn(x: number, y: number, reach?: number) {
    const zoom = Math.max(map.scale.x, CLOSE_UP);
    moveCamera(map.toGlobal({ x, y }), viewMiddle(reach ?? ringReach(zoom)), zoom);
  }

  /** Fit both ends of a blocked drive between the open cards. */
  function showBlockedTrip(home: { x: number; y: number }, work: { x: number; y: number }) {
    const left = find('#mission-card').getBoundingClientRect().right;
    const right = find('#inspector').getBoundingClientRect().left;
    const middle = viewMiddle(PIN_REACH);
    const zoom = Math.min(
      CLOSE_UP,
      (right - left - 80) / Math.max(1, Math.abs(work.x - home.x)),
      (middle.height - 100) / Math.max(1, Math.abs(work.y - home.y)),
    );
    if (zoom < minZoom) return centreOn(work.x, work.y, PIN_REACH);
    const centre = map.toGlobal({ x: (home.x + work.x) / 2, y: (home.y + work.y) / 2 });
    moveCamera(centre, { x: (left + right) / 2, y: middle.y }, zoom);
  }

  /** Include bends and both directions, with room for the line manager. */
  function showBusLine(points: [number, number][]) {
    const middle = viewMiddle(PIN_REACH);
    const panel = find('#bus-panel');
    const card = panel.hidden ? find('#overlay-panel') : panel;
    const right = desktop.matches ? card.getBoundingClientRect().left : app.screen.width;
    const left = desktop.matches ? Math.min(find('#mission-card').getBoundingClientRect().right, right / 2) : 0;
    let x1 = Infinity, x2 = -Infinity, y1 = Infinity, y2 = -Infinity;
    for (const [x, y] of points) {
      x1 = Math.min(x1, x);
      x2 = Math.max(x2, x);
      y1 = Math.min(y1, y);
      y2 = Math.max(y2, y);
    }
    const zoom = Math.min(CLOSE_UP, (right - left - 64) / Math.max(1, x2 - x1),
      (middle.height - 64) / Math.max(1, y2 - y1));
    const centre = map.toGlobal({ x: (x1 + x2) / 2, y: (y1 + y2) / 2 });
    moveCamera(centre, { x: (left + right) / 2, y: middle.y }, zoom);
  }

  function followPoint(x: number, y: number) {
    map.position.set(app.screen.width / 2 - x * map.scale.x,
      (app.screen.height - 80) / 2 - y * map.scale.y);
    cameraMoved = true;
  }

  fitMap();
  // A town that was kept shows the part of it that the player left, if any
  // of its roads are in that part: nobody is left looking at grass.
  if (saved) {
    const { left, top, right, bottom } = bounds();
    const { x, y } = saved;
    const zoom = Math.min(MAX_ZOOM, Math.max(minZoom, saved.zoom));
    const [wide, high] = [app.screen.width / 2 / zoom, app.screen.height / 2 / zoom];
    if (x + wide > left && x - wide < right && y + high > top && y - high < bottom) {
      map.scale.set(zoom);
      map.position.set(app.screen.width / 2 - x * zoom, app.screen.height / 2 - y * zoom);
      cameraMoved = true;
    }
  }
  app.renderer.on('resize', fitMap);

  function viewport(): Bounds {
    const [left, top] = toMap({ x: 0, y: 0 });
    const [right, bottom] = toMap({ x: app.screen.width, y: app.screen.height });
    return { left, top, right, bottom };
  }

  return { viewport, zoom: () => map.scale.x, camera, moveCamera, panCamera, centreOn, toMap, showBusLine, showBlockedTrip, followPoint };
}
