import assert from 'node:assert/strict';
import test from 'node:test';
import { stats, validate } from './phone.mjs';

test('nearest rank and strict refresh budgets, including exact boundaries', () => {
  const values = Array.from({ length: 100 }, (_, i) => 100 - i);
  assert.deepEqual(stats(values).times, [50, 95, 99, 100]);
  assert.deepEqual(stats([1000 / 120, 1000 / 60, 1000 / 30, 50, 51]).over, [4, 3, 2, 1]);
  assert.equal(stats([]), null);
});

function sample() {
  return ['close', 'full', 'zoom'].flatMap(view => [false, true].map(playing => ({
    view, playing, tick: 100, endTick: playing ? 140 : 100, width: 430, height: 932,
    frames: Array.from({ length: 240 }, (_, i) => ({
      tick: 100 + (playing ? Math.floor((i + 1) / 6) : 0), vehicles: 500, intervalMs: 9, scheduledMs: 8.33, draws: +(view === 'zoom'),
      trafficDraws: +playing, zoom: view === 'close' ? 4 : view === 'full' ? 0.06 :
        0.06 * (4 / 0.06) ** (1 - Math.abs((i + 1) % 60 / 30 - 1)),
    })),
  })));
}

test('allow static paused views but reject missing work and interrupted runs', () => {
  validate(sample());
  for (const change of [
    run => run.pop(),
    run => run[0].frames.pop(),
    run => run[0].endTick++,
    run => run[3].endTick = 100,
    run => run[2].tick++,
    run => run[5].width = 932,
    run => run[1].frames.forEach(f => f.trafficDraws = 0),
    run => run[4].frames.forEach(f => f.draws = 0),
    run => run[4].frames[2].zoom = 4,
    run => run.slice(4).forEach(t => t.frames.forEach(f => f.zoom = 4)),
    run => run[0].frames[2].tick++,
    run => run[3].frames.at(-1).tick--,
    run => run[5].frames[0].vehicles = 0,
    run => run[0].frames[0].intervalMs = 0,
  ]) {
    const run = sample();
    change(run);
    assert.throws(() => validate(run));
  }
});
