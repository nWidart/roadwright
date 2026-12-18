import test from 'node:test';
import assert from 'node:assert/strict';
import { setupPointer } from '../src/input/pointer.ts';

function fixture(brush = false) {
  const events = [];
  const canvas = Object.assign(new EventTarget(), {
    setPointerCapture() {}, removeAttribute() {}, toggleAttribute() {},
  });
  const input = setupPointer(canvas, {
    zoom: () => 2,
    toMap: ({ x, y }) => [x / 2, y / 2],
    panCamera: (x, y) => events.push(['pan', x, y]),
    canOrbit: true,
    turn: direction => events.push(['turn', direction]),
    orbit: (x, y) => events.push(['orbit', x, y]),
    rememberView() {},
    moveCamera: (from, to, zoom) => events.push(['zoom', from.x, to.x, zoom]),
  }, {
    stopFollowing() {}, showPreview() {}, doubleClick() {},
    start(press, button) {
      press.pans = button !== 0;
      if (brush) press.path = [press.x / 2, press.y / 2];
      events.push(['start', press.x]);
    },
    extend: path => events.push(['extend', ...path]),
    drag: (press, point, first) => events.push(['drag', point.x, first]),
    cancel: press => events.push(['cancel', press.x]),
    release: (press, button) => events.push(['release', press.dragged, button, input.press]),
  });
  function send(type, x, id = 1, button = 0, modifiers = {}) {
    canvas.dispatchEvent(Object.assign(new Event('pointer' + type), {
      pointerType: 'touch', pointerId: id, button, offsetX: x, offsetY: 0, ...modifiers,
    }));
  }
  return { input, events, send };
}

test('keyboard confirmation uses one left click and cannot interrupt a drag', () => {
  const { input, events, send } = fixture();
  input.confirm({ x: 7, y: 12 });
  send('down', 10);
  input.confirm({ x: 8, y: 12 });
  send('up', 10);
  assert.deepEqual(events, [
    ['start', 7], ['release', false, 0, null], ['start', 10], ['release', false, 0, null],
  ]);
});

test('a drag starts past six pixels and stays a drag on returning to the start', () => {
  const { send, events } = fixture();
  send('down', 10);
  send('move', 16);
  send('move', 17);
  send('move', 10);
  send('up', 10);
  assert.deepEqual(events, [
    ['start', 10], ['drag', 17, true], ['drag', 10, false], ['release', true, 0, null],
  ]);
});

test('a right click stays a click until dragged, then pans from the previous point', () => {
  const { send, events } = fixture();
  send('down', 10, 1, 2);
  send('up', 10, 1, 2);
  send('down', 10, 1, 2);
  send('move', 15);
  send('move', 18);
  send('up', 18, 1, 2);
  assert.deepEqual(events, [
    ['start', 10], ['release', false, 2, null], ['start', 10], ['pan', 3, 0], ['release', true, 2, null],
  ]);
});

test('a pinch cancels the tool once and neither finger can finish the stroke', () => {
  const { send, events, input } = fixture();
  send('down', 10);
  send('down', 20, 2);
  send('move', 30, 2);
  send('up', 30, 2);
  send('move', 40);
  send('up', 40);
  assert.deepEqual(events, [['start', 10], ['cancel', 10], ['zoom', 15, 20, 4]]);
  assert.equal(input.point, null);
});

test('a cancelled press cannot commit and leaves the next tap usable', () => {
  const { send, events } = fixture();
  send('down', 0);
  send('cancel', 0);
  send('up', 0);
  send('down', 5, 2);
  send('up', 5, 2);
  assert.deepEqual(events, [['start', 0], ['cancel', 0], ['start', 5], ['release', false, 0, null]]);
});

test('a brush samples metres on the map even before the drag threshold', () => {
  const { send, events } = fixture(true);
  send('down', 10);
  send('move', 11);
  send('move', 12);
  send('move', 13);
  send('move', 14);
  send('up', 14);
  assert.deepEqual(events, [
    ['start', 10], ['extend', 5, 0, 6, 0], ['extend', 5, 0, 6, 0, 7, 0], ['release', false, 0, null],
  ]);
});

test('the middle button turns the camera without starting a tool or picking a plot', () => {
  const { events, send } = fixture(true);
  send('down', 10, 1, 1);
  send('move', 46);
  send('up', 46, 1, 1);
  assert.deepEqual(events, [['orbit', 36, 0]]);
});

test('Command-click turns once, even with a small wobble, unless cancelled', () => {
  const { events, send } = fixture(true);
  send('down', 10, 1, 0, { metaKey: true });
  send('move', 12);
  send('up', 12);
  send('down', 20, 1, 0, { metaKey: true });
  send('cancel', 20);
  assert.deepEqual(events, [['turn', 1]]);
});

test('Command-drag orbits without a tool stroke or a step on release', () => {
  const { events, send } = fixture(true);
  send('down', 10, 1, 0, { metaKey: true });
  send('move', 12);
  send('move', 30);
  send('move', 10);
  send('up', 10);
  assert.deepEqual(events, [['orbit', 20, 0], ['orbit', -20, 0]]);
});

test('aiming pans under a fixed target and only confirmation uses the tool', () => {
  const { send, events, input } = fixture(true);
  const target = { x: 50, y: 30 };
  input.setTarget(target);
  send('down', 10);
  send('move', 30);
  send('up', 30);
  send('down', 20);
  send('down', 30, 2);
  send('move', 40, 2);
  send('up', 40, 2);
  send('up', 20);
  send('leave', 20);
  assert.deepEqual(input.point, target);
  assert.deepEqual(events, [['pan', 20, 0], ['zoom', 25, 30, 4]]);
  input.confirm(target);
  assert.deepEqual(events.slice(-2), [['start', 50], ['release', false, 0, null]]);
  input.setTarget(null);
  send('down', 12);
  send('up', 12);
  assert.deepEqual(events.slice(-2), [['start', 12], ['release', false, 0, null]]);
});

test('after placement the next tap restores the preview without another edit', () => {
  const { send, events, input } = fixture();
  const target = { x: 50, y: 30 };
  input.setTarget(target);
  input.clearPoint();
  assert.equal(input.point, null);
  send('down', 85);
  input.confirm(target);
  send('up', 85);
  assert.deepEqual(input.point, target);
  assert.deepEqual(events, [['zoom', 85, 50, 2]]);
});

test('Space takes the whole mouse drag away from the brush, even when released first', () => {
  const { input, events, send } = fixture(true);
  const mouse = (type, x) => send(type, x, 1, 0, { pointerType: 'mouse' });
  input.held.space = 'pending';
  mouse('down', 10);
  assert.equal(input.held.space, 'used');
  input.held.space = null;
  mouse('move', 30);
  mouse('up', 30);
  assert.deepEqual(events, [['pan', 20, 0]]);
  mouse('down', 40);
  assert.deepEqual(events.at(-1), ['start', 40]);
});

test('holding Space allows repeated pans and a click without activating the tool', () => {
  const { input, events, send } = fixture();
  input.held.space = 'pending';
  for (const distance of [0, 3, 25]) {
    const mouse = { pointerType: 'mouse' };
    send('down', 10, 1, 0, mouse);
    if (distance) send('move', 10 + distance, 1, 0, mouse);
    send('up', 10 + distance, 1, 0, mouse);
  }
  assert.deepEqual(events, [['pan', 3, 0], ['pan', 25, 0]]);
});
