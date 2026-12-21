import assert from 'node:assert/strict';
import test from 'node:test';
import { beforeTiming, phaseLayout, reading } from '../src/junctions/signal-readings.ts';

const phases = [
  { green: 15, moves: [[1, 2, 1], [1, 3, 0]] },
  { green: 12, moves: [[4, 5, 1]] },
];
const measured = { samples: 1200, peak: 3, green: 150, used: 45 };
const plan = { phases, history: [measured, { ...measured, used: 0 }] };
const layout = phaseLayout(7, 'roads', phases);

test('a timing change preserves both approaches and the original window through repeated clicks', () => {
  const before = beforeTiming(undefined, layout, plan);
  assert.equal(reading(before, 0, 0.1), 'Before · 15 s green · Peak 3 · 30% used over 120 s');
  assert.equal(reading(before, 1, 0.1), 'Before · 12 s green · Peak 3 · 0% used over 120 s');
  const empty = { ...plan, history: plan.history.map(() => ({ samples: 0, green: 0 })) };
  assert.equal(beforeTiming(before, layout, empty), before);
  assert.equal(beforeTiming(undefined, layout, empty), undefined);
  const partial = { ...plan, history: [{ samples: 25, peak: 2, green: 0, used: 0 }] };
  assert.equal(reading(beforeTiming(undefined, layout, partial), 0, 0.1),
    'Before · 15 s green · Peak 2 · No green measured over 2.5 s');
});

test('only duration edits keep the same ordered approaches and movements', () => {
  const [a, b] = phases;
  assert.equal(phaseLayout(7, 'roads', [{ ...a, green: 19 }, b]), layout);
  for (const changed of [
    phaseLayout(8, 'roads', phases), phaseLayout(7, 'rebuilt', phases),
    phaseLayout(7, 'roads', [b, a]), phaseLayout(7, 'roads', [a, a]),
    phaseLayout(7, 'roads', [a, { ...b, moves: [[4, 5, 0]] }]),
    phaseLayout(7, 'roads', [a, { ...b, moves: [[9, 5, 1]] }]),
  ]) assert.notEqual(changed, layout);
});

test('a generated timing edit resets just its junction and keeps the measured two minutes', async () => {
  const { Sim } = await import('./hamlet.mjs');
  const { readFileSync } = await import('node:fs');
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  try {
    sim.set_generated_play(true);
    const node = sim.junction_at(-39, 47, 3);
    const other = sim.junction_at(126, 47, 3);
    const read = id => JSON.parse(sim.light_plan(id));
    sim.set_lights(node, true);
    sim.set_lights(other, true);
    for (let tick = 0; tick < 1250; tick++) sim.step();
    const snapshot = read(node);
    const adjacent = read(other).history;
    const key = () => phaseLayout(node, JSON.stringify([sim.junction_schematic(node), sim.junction_links(node)]), read(node).phases);
    const before = beforeTiming(undefined, key(), snapshot);
    assert.equal(before.history[0].samples, 1200);
    sim.set_phase_green(node, 0, snapshot.phases[0].green + 2);
    assert.equal(key(), before.layout);
    assert.equal(read(node).history[0].samples, 0);
    assert.deepEqual(read(other).history, adjacent);
    assert.match(reading(before, 0, 0.1), /over 120 s$/);
    sim.phase_move(node, 0, 1);
    assert.notEqual(key(), before.layout);
    assert(sim.undo());
    assert.equal(key(), before.layout);
    assert(sim.redo());
    assert.notEqual(key(), before.layout);
  } finally {
    sim.free();
  }
});
