// Summarise one or several simulator runs of the same build.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const runs = process.argv.slice(2).map(path => JSON.parse(readFileSync(path, 'utf8')));
assert(runs.length, 'Pass one or more zoom.json files');
for (const run of runs) {
  assert.equal(run.length, 4, 'Wait for both towns to finish');
  for (const [index, sweep] of run.entries()) {
    assert.equal(sweep.name, index < 2 ? 'River' : 'level-100');
    assert.equal(sweep.playing, index % 2 === 1);
    assert.equal(sweep.frames.length, 120);
    assert(sweep.frames.some(frame => frame.draws), 'No map draws recorded');
    assert.deepEqual(sweep.frames.map(f => f.zoom), runs[0][index].frames.map(f => f.zoom));
  }
}
for (const [index, sweep] of runs[0].entries()) {
  const frames = runs.flatMap(run => run[index].frames);
  const values = key => frames.map(frame => frame[key]);
  const sum = key => values(key).reduce((a, b) => a + b, 0);
  console.log(sweep.name, sweep.clock, sweep.playing ? 'playing' : 'paused',
    frames.length, 'callbacks', sum('updates'), 'SwiftUI updates', sum('draws'), 'draws',
    Math.min(...values('vehicles')), 'to', Math.max(...values('vehicles')), 'vehicles',
    Math.round(Math.max(...runs.map(run => run[index].peakMiB))), 'MiB peak RSS');
  for (const key of ['cameraMs', 'staticMs', 'drawMs', 'cpuMs', 'scheduledMs', 'intervalMs']) {
    const samples = frames.filter(f => f.draws || !['drawMs', 'cpuMs', 'staticMs'].includes(key))
      .map(f => f[key]).sort((a, b) => a - b);
    const times = [50, 95, 99, 100].map(p => samples[Math.ceil(samples.length * p / 100) - 1].toFixed(2));
    const over = [8.33, 16.67, 33.33, 50].map(ms => samples.filter(t => t > ms).length);
    console.log(' ', key, 'p50/95/99/max', times.join('/'), 'over 8.33/16.67/33.33/50 ms', over.join('/'));
  }
}
