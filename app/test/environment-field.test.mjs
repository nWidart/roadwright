import test from 'node:test';
import assert from 'node:assert/strict';
import { field } from '../src/map/environment-field.ts';

const sample = (sources, roads = [], moving) => {
  const air = new Float32Array(41 ** 2), noise = air.slice();
  field(air, noise, 41, -20.5, -20.5, 1, Float32Array.from(sources), Float32Array.from(roads), moving);
  return (x, y) => [air[(y + 20) * 41 + x + 20], noise[(y + 20) * 41 + x + 20]];
};

test('a circular field holds its core, eases to zero and adds neighbours before colouring', () => {
  const read = sample([0, 0, 0.375, 16, 0.25, 8]);
  assert.deepEqual(read(4, 0), [0.375, Math.fround(0.25 * 20 / 27)]);
  assert.deepEqual(read(6, -8), [0.1875, 0]);
  assert.deepEqual(read(16, 0), [0, 0]);
  const both = sample([-1, 0, 0.75, 16, 0.25, 8, 1, 0, 0.5, 16, 0.5, 8]);
  assert.deepEqual(both(0, 0), [Math.fround(0.45), Math.fround(0.35)]);
});

test('street noise follows bends without stacking at vertices and adds to nearby industry', () => {
  const read = sample([10, 0, 0, 0, 0.125, 4], [0.25, 8, 4, -10, 0, 10, 0, 10, 0, 10, 16,
    0.25, 4, 2, -15, 15, -12, 15]);
  assert.deepEqual(read(10, 0), [0, Math.fround(0.35)]);
  assert.deepEqual(read(0, 5), [0, 0.125]);
  assert.deepEqual(read(10, 15), [0, 0.25]);
  assert.deepEqual(read(-13, 15), [0, 0.25]);
  assert.deepEqual(read(-5, 12), [0, 0]);
});

test('relocation removes only the original emitter from the background', () => {
  const read = sample([-10, 0, 1, 8, 1, 8, 10, 0, 1, 8, 1, 8], [], [-10, 0]);
  assert.deepEqual(read(-10, 0), [0, 0]);
  assert.deepEqual(read(10, 0), [Math.fround(0.45), Math.fround(0.35)]);
});

test('splitting a street adds no extra noise at the join', () => {
  const read = sample([0, 0, 0, 0, 0.125, 4],
    [0.125, 8, 2, -10, 0, 0, 0, 0.125, 8, 2, 0, 0, 10, 0]);
  assert.deepEqual(read(0, 0), [0, 0.25]);
});
