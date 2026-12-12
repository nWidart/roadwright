import assert from 'node:assert/strict';
import test from 'node:test';
import { Grid } from '../src/tools/grid.ts';

test('a grid needs two points at least 12 metres apart before it can expand', () => {
  const grid = new Grid();
  assert.equal(grid.back(), false);
  assert.equal(grid.start(10, 0, true), true);
  assert.equal(grid.start(21.99, 0, true), false);
  assert.equal(grid.axis, null);
  assert.equal(grid.start(22, 0, true), true);
  assert.deepEqual(grid.axis, [22, 0]);
  assert.equal(grid.back(), true);
  assert.deepEqual(grid.origin, [10, 0]);
  assert.equal(grid.axis, null);
  assert.equal(grid.back(), true);
  assert.equal(grid.origin, null);
});

test('the second click uses the same angle as the preview and can skip snapping', () => {
  const grid = new Grid();
  grid.start(10, 20, true);
  const point = grid.endpoint(40, 23, true);
  assert.deepEqual(point, [10 + Math.hypot(30, 3), 20]);
  grid.start(40, 23, true);
  assert.deepEqual(grid.axis, point);
  grid.back();
  grid.start(40, 23, false);
  assert.deepEqual(grid.axis, [40, 23]);
  grid.reset();
  assert.equal(grid.origin, null);
  assert.equal(grid.axis, null);
});
