import test from 'node:test';
import assert from 'node:assert/strict';
import { RoadStroke } from '../src/tools/road-stroke.ts';

test('movement before the hold threshold commits to drawing even after a pause', () => {
  const stroke = new RoadStroke([0, 0], 2, 0);
  stroke.move([11, 0], 100);
  assert.equal(stroke.direct, false);
  stroke.move([12, 0], 184);
  stroke.move([30, 0], 300);
  assert.equal(stroke.direct, true);
  const aim = new RoadStroke([0, 0], 2, 0);
  aim.move([20, 0], 185);
  assert.equal(aim.direct, false);
});

test('measure sparse samples at the raw midpoint even when the start snapped sideways', () => {
  const stroke = new RoadStroke([0, 12], 1, 0);
  stroke.move([30, 12], 90);
  stroke.move([100, 12], 210);
  assert.equal(stroke.corner([0, 0]), undefined);
  const bowed = new RoadStroke([0, 12], 1, 0);
  bowed.move([25, 30], 90);
  bowed.move([100, 12], 210);
  assert.deepEqual(bowed.corner([0, 0]), [50, 36]);
});
