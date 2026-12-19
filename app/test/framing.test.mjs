import test from 'node:test';
import assert from 'node:assert/strict';
import { reveal, townFrame } from '../src/map/framing.ts';

test('move only a covered selection and leave room for its ring', () => {
  const panel = { left: 700, top: 100, bottom: 500, right: 1000 };
  assert.deepEqual(reveal(640, 200, panel, 1000, 70, 600), [0, 0]);
  assert.deepEqual(reveal(720, 200, panel, 1000, 70, 600), [-44, 0]);
  assert.deepEqual(reveal(940, 490, panel, 1000, 70, 600), [0, 34]);
  const phone = { left: 8, right: 382, top: 140, bottom: 420 };
  assert.deepEqual(reveal(15, 155, phone, 390, 120, 580), [0, 289]);
});

test('fit detached lots as well as roads without changing an empty tile', () => {
  const empty = { left: Infinity, top: Infinity, right: -Infinity, bottom: -Infinity };
  assert.deepEqual(townFrame(empty, []), empty);
  const road = { left: 50, top: 100, right: 200, bottom: 100 };
  const lot = { left: -80, top: -80, right: -20, bottom: -15 };
  assert.deepEqual(townFrame(road, [lot]), { left: 0, top: 0, right: 200, bottom: 100 });
  assert.equal(road.left, 50);
});
