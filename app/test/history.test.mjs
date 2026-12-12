// Run with node --test app/test/history.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';
import { TownHistory, plot } from '../src/progress/history.ts';

function town() {
  return {
    tick: 0,
    drive: -1,
    happy: -1,
    clock() { return String(this.tick); },
    glance() { return [12, 1, 2, 1.5, this.drive, this.happy, 1]; },
    vehicle_count() { return this.tick / 10; },
    budget() { return 400 - this.tick; },
    queued_vehicles() { return this.tick % 3; },
  };
}

test('capture the first reading, then every half hour of simulation, even in a fast frame', () => {
  const sim = town();
  const history = new TownHistory(sim, 2400);
  const frame = steps => {
    for (let i = 0; i < steps; i++) {
      sim.tick++;
      history.step();
    }
  };
  frame(49);
  frame(0);
  assert.deepEqual(history.samples, [{ clock: '0', people: 12, vehicles: 0, trips: null, queues: 0, money: 400, happiness: null }]);
  sim.drive = 13.83;
  sim.happy = 0.676;
  frame(101);
  assert.deepEqual(history.samples.slice(1), [
    { clock: '50', people: 12, vehicles: 5, trips: 13.8, queues: 2, money: 350, happiness: 68 },
    { clock: '100', people: 12, vehicles: 10, trips: 13.8, queues: 1, money: 300, happiness: 68 },
    { clock: '150', people: 12, vehicles: 15, trips: 13.8, queues: 0, money: 250, happiness: 68 },
  ]);
});

test('hold one day including both endpoints and start fresh even on the same map', () => {
  const sim = town();
  const history = new TownHistory(sim, 2400);
  sim.happy = 0;
  for (let i = 0; i < 5000; i++) {
    sim.tick++;
    history.step();
  }
  assert.equal(history.samples.length, 49);
  assert.equal(history.samples[0].clock, '2600');
  assert.equal(history.samples.at(-1).happiness, 0);
  assert.equal(history.samples.at(-1).money, -4600);
  const reopened = new TownHistory(sim, 2400);
  assert.equal(reopened.samples.length, 1);
  assert.equal(reopened.samples[0].clock, '5000');
});

test('plot real zeros, single readings and gaps without filling missing periods', () => {
  assert.equal(plot([null, null]), null);
  const flat = plot([0, 0]);
  assert.equal(flat.low, 0);
  assert.equal(flat.high, 0);
  assert.equal(flat.lines[0][0].y, flat.lines[0][1].y);
  const first = plot([100]);
  assert.ok(Number.isFinite(first.lines[0][0].x));
  assert.ok(Number.isFinite(first.lines[0][0].y));
  const graph = plot([null, 20, null, 0, 40, null]);
  assert.deepEqual(graph.lines.map(line => line.length), [1, 2]);
  assert.equal(graph.low, 0);
  assert.equal(graph.high, 40);
  const [[a], [b, c]] = graph.lines;
  assert.deepEqual(graph.points, [null, a, null, b, c, null]);
  assert.ok(a.x > 0 && b.x - a.x === 2 * (c.x - b.x));
  assert.ok(b.y > a.y && a.y > c.y);
});
