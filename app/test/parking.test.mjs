import assert from 'node:assert/strict';
import test from 'node:test';
import { runnerImport } from 'vite';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { Parking } } = await runnerImport('./src/map/parking.ts', { root, configFile: false });

test('an arrival turns off the road, keeps its bay and frees it on departure', () => {
  const parking = new Parking();
  parking.layout([5], [{ heading: Math.PI, bays: [[0, 4], [0, -4]], loading: [0, 0] }]);
  parking.update([5, 1, 5, 2], [5, 2, 0, 10, 0, Math.PI/2, 3]);
  const car = time => parking.vehicles(time).find(v => v.paint === 2);
  assert.equal(car(3).x, 10);
  assert.ok(car(4).x < 10 && car(4).x > 0);
  assert.ok(Math.abs(car(10).y + 4) < 1e-6);
  parking.update([5, 2], []);
  assert.equal(car(11).y, car(10).y);
  parking.update([], []);
  assert.equal(parking.vehicles(12).length, 0);
});

test('a truck unloads separately from people and leaves after a short stay', () => {
  const parking = new Parking();
  parking.layout([5], [{ heading: Math.PI, bays: [[0, 4]], loading: [0, 0] }]);
  const arrival = [5, 9, 2, 12, 0, 1, 0];
  parking.update([5, 1, 5, 2], arrival);
  const vehicles = parking.vehicles(6);
  assert.equal(vehicles.length, 2);
  assert.ok(vehicles.some(v => v.cls === 2 && v.paint === 9 && Math.abs(v.y) < 1e-6));
  parking.update([5, 1], []);
  assert.equal(parking.vehicles(30).length, 1);
});

test('a full lot shows an arriving driver and keeps the remaining car after they leave', () => {
  const parking = new Parking();
  parking.layout([5], [{ heading: 0, bays: [[0, 4]] }]);
  parking.update([5, 1], []);
  parking.update([5, 1, 5, 2], [5, 2, 0, -10, 0, 0, 0]);
  assert.deepEqual(parking.vehicles(2).map(v => v.paint), [2]);
  parking.update([5, 1], []);
  assert.deepEqual(parking.vehicles(6).map(v => v.paint), [1]);
});
