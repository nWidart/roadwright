import test from 'node:test';
import assert from 'node:assert/strict';
import { streetDetail } from '../src/audio/street.ts';

const models = [{kind: 0}, {kind: 1}, {kind: 3}, {kind: 2}];
const view = { left: 0, right: 100, top: 0, bottom: 80 };
const house = [20, 32, 0, 0, 10, 10];
const shop = [60, 40, 0, 1, 25, 30];
const mill = [50, 40, 0, 2, 60, 55];

test('street sounds come from the nearest open building in view', () => {
  const town = new Float32Array([...house, ...mill, ...shop]);
  const pick = (...closed) => streetDetail(town, models, view, new Set(closed));
  assert.deepEqual(pick(), { sound: 'mill', pan: 0 });
  assert.equal(pick(1).sound, 'steps');
  assert.ok(pick(1).pan > 0);
  assert.equal(pick(1, 2).sound, 'door');
  assert.ok(pick(1, 2).pan < 0);
  assert.equal(pick(0, 1, 2), undefined);
  const beyond = new Float32Array([101, 40, 0, 0, 8, 8, 50, 45, 0, 3, 10, 10]);
  assert.equal(streetDetail(beyond, models, view, new Set()), undefined);
});
