import type { View } from '../map/camera';

export interface Point { x: number; y: number }

export interface Press extends Point {
  pans: boolean;
  spacePan?: boolean;
  dragged: boolean;
  startedRoad: boolean;
  roundabout?: boolean;
  picked?: boolean;
  touch?: boolean;

  /** Where on the map the pointer went while changing roads, x, y pairs. */
  path: number[] | null;
  /** Whether it is putting up buildings, and how many it has put up. */
  placing: boolean;
  placed: number;
  /** How many vehicles the Clear brush has taken off the road. */
  cleared: number;
}

interface Actions {
  stopFollowing(): void;
  start(press: Press, button: number): void;
  drag(press: Press, point: Point, first: boolean): void;
  extend(path: number[]): void;
  release(press: Press, button: number): void;
  cancel(press: Press): void;
  doubleClick(): void;
  showPreview(): void;
}

/** How far the pointer moves with a button down before it is a drag, px. */
const DRAG_START = 6;

export type PointerInput = ReturnType<typeof setupPointer>;

/** A press belongs to one tool until it ends or a second finger takes over. */
export function setupPointer(
  canvas: HTMLCanvasElement,
  view: Pick<View, 'moveCamera' | 'panCamera' | 'zoom' | 'toMap' | 'orbit' | 'turn' | 'rememberView' | 'canOrbit'>,
  actions: Actions,
  bindings = { straight: 'Shift', unsnap: 'Alt' },
) {
  const { moveCamera, panCamera, zoom, toMap } = view;
  let press: Press | null = null;
  let pointer: Point | null = null;
  let orbiting: { id: number; from: Point; click: boolean } | null = null;
  // In Aim mode the tool stays on a fixed screen point. Only Place uses it.
  let target: Point | null = null;
  let pan: Point | null = null;
  let tapped: Point | null = null;
  let moved = false;
  let mouse = false;
  /** Modifier keys as of the latest event that reported them. */
  const held = { shift: false, alt: false, space: null as null | 'pending' | 'used' };
  /** The fingers that are down on the map and where each one is, px. Two of
   *  them move the map whatever tool is in hand. */
  const fingers = new Map<number, Point>();

  canvas.addEventListener(
    'wheel',
    (event) => {
      event.preventDefault();
      // Keep the point under the cursor where it is.
      const cursor = { x: event.offsetX, y: event.offsetY };
      moveCamera(cursor, cursor, zoom() * Math.exp(-event.deltaY * 0.0015));
    },
    { passive: false },
  );

  /** The point between the first two fingers on the map and how far apart
   *  they are, px. */
  function pinch() {
    const [a, b] = [...fingers.values()];
    // Never 0 apart, so that one spread can be divided by another.
    const spread = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, spread };
  }

  /** Calls off what the pointer that is down was doing, so that nothing is
   *  built when it lifts. */
  function callOffPress() {
    if (!press) return;
    actions.cancel(press);
    press = null;
    canvas.removeAttribute('data-panning');
    actions.showPreview();
  }

  function track(event: PointerEvent | KeyboardEvent) {
    if ('pointerType' in event) mouse = event.pointerType === 'mouse';
    const down = (key: string, previous: boolean) =>
      key === 'Shift' ? event.shiftKey : key === 'Alt' ? event.altKey : previous;
    held.shift = down(bindings.straight, held.shift);
    held.alt = down(bindings.unsnap, held.alt);
  }

  canvas.addEventListener('pointerdown', (event) => {
    actions.stopFollowing();
    if (target || event.pointerType === 'touch') {
      fingers.set(event.pointerId, { x: event.offsetX, y: event.offsetY });
      if (target) {
        canvas.setPointerCapture(event.pointerId);
        pan = tapped = fingers.size === 1 ? fingers.get(event.pointerId)! : null;
        return;
      }
      if (fingers.size > 1) {
        // A second finger means the two are there to move the map. No tool
        // is at work under either of them.
        pointer = null;
        return callOffPress();
      }
    }
    if (press || orbiting !== null) return;
    track(event);
    canvas.setPointerCapture(event.pointerId);
    const commandClick = event.button === 0 && event.metaKey;
    if (view.canOrbit && (commandClick || event.button === 1 || (event.button === 2 && event.shiftKey))) {
      event.preventDefault();
      pointer = { x: event.offsetX, y: event.offsetY };
      orbiting = { id: event.pointerId, from: pointer, click: commandClick };
      canvas.toggleAttribute('data-panning', true);
      return;
    }
    const spacePan = held.space !== null && event.button === 0 && mouse;
    begin({ x: event.offsetX, y: event.offsetY }, event.button, event.pointerType === 'touch', spacePan);
  });

  function begin(point: Point, button: number, touch = false, spacePan = false) {
    pointer = point;
    press = {
      ...pointer, touch, spacePan, pans: spacePan, dragged: false, startedRoad: false,
      path: null, placing: false, placed: 0, cleared: 0,
    };
    if (spacePan) {
      held.space = 'used';
      canvas.toggleAttribute('data-panning', true);
      actions.showPreview();
    } else actions.start(press, button);
  }

  canvas.addEventListener('pointermove', (event) => {
    moved = true;
    track(event);
    const here = { x: event.offsetX, y: event.offsetY };
    if (orbiting) {
      if (event.pointerId !== orbiting.id) return;
      const dx = here.x - orbiting.from.x, dy = here.y - orbiting.from.y;
      if (orbiting.click && Math.hypot(dx, dy) <= DRAG_START) return;
      orbiting.click = false;
      orbiting.from = pointer = here;
      return view.orbit(dx, dy);
    }
    const finger = fingers.get(event.pointerId);
    if (finger) {
      if (target) pointer = target;
      const before = fingers.size > 1 ? pinch() : null;
      fingers.set(event.pointerId, here);
      if (before) {
        // Two fingers: the map follows the point between them, and zooms as
        // they move apart or together.
        const after = pinch();
        return moveCamera(before, after, (zoom() * after.spread) / before.spread);
      }
      if (target && pan) {
        if (tapped && Math.hypot(here.x - tapped.x, here.y - tapped.y) <= DRAG_START) return;
        tapped = null;
        panCamera(here.x - pan.x, here.y - pan.y);
        pan = here;
        return actions.showPreview();
      }
      // A finger left on the map after two moved it does nothing more.
      if (!press) return;
    }
    if (target) return;
    // Safari reports no `movementX` for a finger, so a drag is measured from
    // where the pointer was.
    const from = pointer ?? here;
    pointer = here;
    if (press) {
      const dragging = press.dragged;
      press.dragged ||= Math.hypot(pointer.x - press.x, pointer.y - press.y) > DRAG_START;
      if (press.dragged && !press.pans) actions.drag(press, pointer, !dragging);
      // A point a metre or more on from the last is enough to follow roads.
      const path = press.path;
      if (path) {
        const [x, y] = toMap(pointer);
        if (Math.hypot(x - path.at(-2)!, y - path.at(-1)!) >= 1) {
          path.push(x, y);
          actions.extend(path);
        }
      }
      if (press.pans && (press.dragged || press.spacePan)) {
        panCamera(pointer.x - from.x, pointer.y - from.y);
        canvas.toggleAttribute('data-panning', true);
      }
    }
    actions.showPreview();
  });

  function endOrbit(event: PointerEvent) {
    if (!orbiting || event.pointerId !== orbiting.id) return;
    const { click } = orbiting;
    orbiting = null;
    canvas.removeAttribute('data-panning');
    if (!click) view.rememberView();
    else if (event.type === 'pointerup') view.turn(1);
  }
  canvas.addEventListener('pointerup', endOrbit);
  canvas.addEventListener('pointercancel', endOrbit);
  canvas.addEventListener('lostpointercapture', endOrbit);
  canvas.addEventListener('pointerup', (event) => {
    if (fingers.delete(event.pointerId) && target) {
      // A tap brings the chosen place to the marker. It never builds.
      if (tapped) {
        pointer = target;
        moveCamera(tapped, target, zoom());
      }
      pan = tapped = null;
      return;
    }
    if (!press) return;
    track(event);
    finish(press, event.button);
  });

  function finish(finished: Press, button: number) {
    press = null;
    canvas.removeAttribute('data-panning');
    if (finished.spacePan) actions.showPreview();
    else actions.release(finished, button);
  }

  canvas.addEventListener('pointercancel', (event) => {
    fingers.delete(event.pointerId);
    pan = tapped = null;
    callOffPress();
  });
  canvas.addEventListener('pointerleave', () => {
    if (press || target) return;
    pointer = null;
    actions.showPreview();
  });
  canvas.addEventListener('contextmenu', (event) => event.preventDefault());
  canvas.addEventListener('dblclick', event => {
    if (!target && !held.space && !(view.canOrbit && event.metaKey)) actions.doubleClick();
  });

  return {
    setTarget(point: Point | null) {
      callOffPress();
      pan = tapped = null;
      target = point;
      this.aim(point);
    },
    aim(point: Point | null) {
      mouse = false;
      pointer = point;
      actions.showPreview();
    },
    confirm(point: Point) {
      if (press || fingers.size) return;
      actions.stopFollowing();
      begin(point, 0);
      if (press) finish(press, 0);
    },
    get mouse() { return mouse; },
    get target() { return target; },
    get point() { return pointer; },
    clearPoint() { pointer = null; },
    get press() { return press; },
    get moved() { return moved; },
    resetMovement() { moved = false; },
    held, track, callOffPress,
  };
}
