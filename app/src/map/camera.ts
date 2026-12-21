import { Application, Container, RendererType } from 'pixi.js';
import { ISO, OVERHEAD, Projection } from './projection';
import { Sim } from '../pkg/sim_wasm.js';
import { find, lessMotion } from '../dom';
import { ringReach } from './lost-time';
import { type Camera } from '../towns/keep';
import { desktop } from '../desktop';
import { MARGIN } from './framing';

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
  const touch = matchMedia('(pointer: coarse)');
  const supports3D = app.renderer.type === RendererType.WEBGL;
  const toggle = find<HTMLButtonElement>('#view-mode');
  const preference = 'roadwright.view';
  let angled = new Projection(Math.PI / 4, ISO);
  const flat = new Projection(0, OVERHEAD);
  let projection = supports3D ? angled : flat;
  const limitTilt = (angle: number) => Math.max(0.44, Math.min(1.25, angle));
  try {
    const value = JSON.parse(localStorage.getItem(preference) ?? 'null');
    if (Number.isFinite(value?.angle) && Number.isFinite(value?.elevation)) {
      angled = new Projection(value.angle, limitTilt(value.elevation));
    }
    projection = supports3D && !value?.flat ? angled : flat;
  } catch { /* The camera works without browser storage. */ }

  // The parent tilts the entire rotated map. Keep map.scale in pixels
  // per metre so existing tools can size their strokes as before.
  function applyProjection() {
    map.rotation = projection.angle;
    map.parent!.scale.y = projection.squash;
    toggle.ariaPressed = String(projection !== flat);
    toggle.title = projection === flat ? 'Show the town in 3D' : 'Switch to a top-down map';
  }

  function place(x: number, y: number, at: { x: number; y: number }, zoom: number) {
    const [u, v] = projection.project(x, y);
    map.scale.set(zoom);
    map.position.set(at.x - zoom * u, (at.y - zoom * v) / projection.squash);
  }

  function changeView(next: Projection, refit = false) {
    if (!supports3D) return;
    const middle = viewMiddle();
    const [x, y] = toMap(middle);
    projection = next;
    if (next !== flat) angled = next;
    applyProjection();
    if (!refit) cameraMoved = true;
    if (cameraMoved) place(x, y, middle, map.scale.x);
    else fitMap();
    showPreview();
  }

  function rememberView() {
    try {
      localStorage.setItem(preference, JSON.stringify({
        flat: projection === flat, angle: angled.angle, elevation: angled.elevation,
      }));
    } catch { /* Keep this view for the current visit. */ }
  }

  let turning = 0;
  function orbit(dx: number, dy: number) {
    turning = 0;
    changeView(new Projection(angled.angle + dx * 0.008, limitTilt(angled.elevation + dy * 0.005)));
  }

  function turn(direction: number) {
    if (!supports3D) return;
    turning += direction * Math.PI / 4;
    if (lessMotion.matches) rotate(1);
  }

  function rotate(seconds: number) {
    if (!turning) return;
    const step = Math.sign(turning) * Math.min(Math.abs(turning), seconds * 4);
    turning -= step;
    changeView(new Projection(angled.angle + step, angled.elevation));
    if (!turning) rememberView();
  }

  find('#camera-controls').hidden = !supports3D;
  find('#turn-left').onclick = () => turn(-1);
  find('#turn-right').onclick = () => turn(1);
  toggle.onclick = () => {
    turning = 0;
    changeView(projection === flat ? angled : flat, true);
    rememberView();
  };
  applyProjection();

  /** The height of the window between the cards along the top and the bars
   *  at the bottom, px, and the middle of it. The cards that reach over the
   *  middle, or within `reach` px of it, count: in a narrow window they
   *  stack down it. */
  function viewMiddle(reach = 0): { x: number; y: number; height: number } {
    const x = app.screen.width / 2;
    // On small screens the bus planner is a bottom sheet.
    const sheet = find('#bus-panel');
    const bottom = !desktop.matches && !sheet.hidden ? sheet.getBoundingClientRect().top
      : touch.matches ? find('#dock').getBoundingClientRect().top - 8 : app.screen.height - BOTTOM_ROOM;
    const cards = touch.matches ? '#top .card:not(#bus-panel, #camera-controls, #touch-zoom)' : '#top .card:not(#bus-panel)';
    const top = [...document.querySelectorAll(cards)]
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
    const inset = scenario && desktop.matches && !touch.matches ? 350 : 0;
    const c = Math.abs(projection.cos), s = Math.abs(projection.sin);
    const wide = r - l + 2 * MARGIN, high = b - t + 2 * MARGIN;
    const zoom = Math.min(
      (app.screen.width - inset) / (wide * c + high * s),
      middle.height / ((wide * s + high * c) * projection.squash),
    );
    // A large city can need a wider view than the usual zoom limit.
    minZoom = Math.min(MIN_ZOOM, zoom);
    if (cameraMoved) return;
    place((l + r) / 2, (t + b) / 2, { x: middle.x + inset / 2, y: middle.y }, zoom);
  }

  /** Where the camera is, to keep with the town: null while the map is
   *  fitted to the window. */
  function camera(): Camera | null {
    if (!cameraMoved) return null;
    const [x, y] = toMap({ x: app.screen.width / 2, y: app.screen.height / 2 });
    return { x, y, zoom: map.scale.x };
  }

  function toMap(point: { x: number; y: number }): [number, number] {
    return projection.ground((point.x - map.x) / map.scale.x, (point.y - map.y * projection.squash) / map.scale.x);
  }

  /** Zooms to `zoom` pixels per metre, as near as the limits allow, and puts
   *  the place on the map that was at `from` in the window at `to`. */
  function moveCamera(from: { x: number; y: number }, to: { x: number; y: number }, zoom: number, minimum = minZoom) {
    const [x, y] = toMap(from);
    zoom = Math.min(MAX_ZOOM, Math.max(minimum, zoom));
    place(x, y, to, zoom);
    cameraMoved = true;
    showPreview();
  }

  /** Put the player back where they were before opening the planning map. */
  function restoreCamera(saved: Camera | null) {
    cameraMoved = saved !== null;
    if (saved) place(saved.x, saved.y, { x: app.screen.width / 2, y: app.screen.height / 2 }, saved.zoom);
    else fitMap();
    showPreview();
  }

  /** Slides the map `x`, `y` pixels across the window. */
  function panCamera(x: number, y: number) {
    setFollowing(false);
    map.x += x;
    map.y += y / projection.squash;
    cameraMoved = true;
  }

  /** Puts the point `x`, `y` on the map in the middle of the window, between
   *  the bars, and zooms in to it if the map is far out. What is shown there
   *  reaches `reach` px to each side: a ring, unless told. */
  function centreOn(x: number, y: number, reach?: number) {
    const zoom = Math.max(map.scale.x, CLOSE_UP);
    moveCamera(map.toGlobal({ x, y }), viewMiddle(reach ?? ringReach(zoom)), zoom);
  }

  /** Frame the neighbouring tile centres, including the corners in 3D. */
  function showTiles(x: number, y: number, size: number) {
    const middle = viewMiddle();
    const span = 2 * size * (Math.abs(projection.cos) + Math.abs(projection.sin));
    const zoom = Math.min(app.screen.width - 64, (middle.height - 64) / projection.squash) / span;
    moveCamera(map.toGlobal({ x, y }), middle, zoom, Math.min(minZoom, zoom));
  }

  /** Fit both ends of a blocked drive between the open cards. */
  function showBlockedTrip(home: { x: number; y: number }, work: { x: number; y: number }) {
    const left = find('#mission-card').getBoundingClientRect().right;
    const right = find('#inspector').getBoundingClientRect().left;
    const middle = viewMiddle(PIN_REACH);
    const [dx, dy] = projection.project(work.x - home.x, work.y - home.y);
    const zoom = Math.min(
      CLOSE_UP,
      (right - left - 80) / Math.max(1, Math.abs(dx)),
      (middle.height - 100) / Math.max(1, Math.abs(dy)),
    );
    if (zoom < minZoom) return centreOn(work.x, work.y, PIN_REACH);
    const centre = map.toGlobal({ x: (home.x + work.x) / 2, y: (home.y + work.y) / 2 });
    moveCamera(centre, { x: (left + right) / 2, y: middle.y }, zoom);
  }

  /** Include bends and both directions, with room for the line manager. */
  function showBusLine(points: [number, number][]) {
    const panel = find('#bus-panel');
    const card = panel.hidden ? find('#overlay-panel') : panel;
    showStreet(points, desktop.matches ? card.getBoundingClientRect().left : app.screen.width);
  }

  function showStreet(points: [number, number][], right = app.screen.width) {
    const middle = viewMiddle(PIN_REACH);
    const left = desktop.matches ? Math.min(find('#mission-card').getBoundingClientRect().right, right / 2) : 0;
    let x1 = Infinity, x2 = -Infinity, y1 = Infinity, y2 = -Infinity;
    for (const point of points) {
      const [x, y] = projection.project(...point);
      x1 = Math.min(x1, x);
      x2 = Math.max(x2, x);
      y1 = Math.min(y1, y);
      y2 = Math.max(y2, y);
    }
    const zoom = Math.min(CLOSE_UP, (right - left - 64) / Math.max(1, x2 - x1),
      (middle.height - 64) / Math.max(1, y2 - y1));
    const [x, y] = projection.ground((x1 + x2) / 2, (y1 + y2) / 2);
    const centre = map.toGlobal({ x, y });
    moveCamera(centre, { x: (left + right) / 2, y: middle.y }, zoom);
  }

  function followPoint(x: number, y: number) {
    place(x, y, { x: app.screen.width / 2, y: (app.screen.height - 80) / 2 }, map.scale.x);
    cameraMoved = true;
  }

  for (const [id, factor] of [['#zoom-in', 1.5], ['#zoom-out', 1 / 1.5]] as const) {
    find(id).onclick = () => {
      const centre = viewMiddle();
      moveCamera(centre, centre, map.scale.x * factor);
    };
  }
  find('#fit-town').onclick = () => {
    setFollowing(false);
    cameraMoved = false;
    fitMap();
    showPreview();
  };

  fitMap();
  // A town that was kept shows the part of it that the player left, if any
  // of its roads are in that part: nobody is left looking at grass.
  if (saved) {
    const { left, top, right, bottom } = bounds();
    const { x, y } = saved;
    const zoom = Math.min(MAX_ZOOM, Math.max(minZoom, saved.zoom));
    const w = app.screen.width / 2 / zoom, h = app.screen.height / 2 / zoom;
    const { right: wide, bottom: high } = projection.groundBounds(-w, -h, w, h);
    if (x + wide > left && x - wide < right && y + high > top && y - high < bottom) {
      place(x, y, { x: app.screen.width / 2, y: app.screen.height / 2 }, zoom);
      cameraMoved = true;
    }
  }
  let width = app.screen.width, height = app.screen.height;
  app.renderer.on('resize', () => {
    const [x, y] = toMap({ x: width / 2, y: height / 2 });
    width = app.screen.width;
    height = app.screen.height;
    fitMap();
    // Keep the same ground in view when a phone rotates. The desktop
    // top-down editor keeps its origin when a panel resizes the window.
    if (cameraMoved && (projection.tilted || touch.matches)) place(x, y, { x: width / 2, y: height / 2 }, map.scale.x);
  });

  function groundBounds(box: Bounds) {
    const zoom = map.scale.x, top = map.y * projection.squash;
    return projection.groundBounds((box.left - map.x) / zoom, (box.top - top) / zoom,
      (box.right - map.x) / zoom, (box.bottom - top) / zoom);
  }

  function viewport(): Bounds {
    return groundBounds({ left: 0, top: 0, right: app.screen.width, bottom: app.screen.height });
  }

  return {
    viewport, groundBounds, zoom: () => map.scale.x, camera, restoreCamera, moveCamera, panCamera, centreOn, toMap,
    showTiles, showBusLine, showStreet, showBlockedTrip, followPoint, orbit, rememberView, turn, rotate,
    canOrbit: supports3D,
    get projection() { return projection; },
  };
}
