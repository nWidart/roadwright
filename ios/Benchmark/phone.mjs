import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

export function stats(values) {
  if (!values.length) return null;
  const sorted = values.toSorted((a, b) => a - b);
  return {
    times: [50, 95, 99, 100].map(p => sorted[Math.ceil(sorted.length * p / 100) - 1]),
    over: [120, 60, 30, 20].map(hz => sorted.filter(ms => ms > 1000 / hz).length),
  };
}

export function validate(run) {
  assert.equal(run.length, 6, 'Wait for all six Alderhaven phases');
  for (const [i, trial] of run.entries()) {
    const { view, playing, tick, endTick, frames } = trial;
    assert.equal(view, ['close', 'full', 'zoom'][Math.floor(i / 2)]);
    assert.equal(playing, i % 2 === 1);
    assert.equal(trial.width, run[0].width);
    assert.equal(trial.height, run[0].height);
    assert.equal(tick, run[0].tick, 'Each view must start at the same tick');
    assert(playing ? endTick > tick : endTick === tick, 'Check playback');
    assert.equal(frames.length, 240);
    assert(frames.every(f => f.vehicles > 0 && f.intervalMs > 0 && f.scheduledMs > 0));
    assert.equal(frames.at(-1).tick, endTick);
    const full = run[2].frames[0].zoom;
    assert(full >= 0.03 && full < 4);
    for (const [j, frame] of frames.entries()) {
      assert(frame.tick >= (frames[j - 1]?.tick ?? tick), 'Tick moved backwards');
      const progress = 1 - Math.abs((j + 1) % 60 / 30 - 1);
      const zoom = view === 'close' ? 4 : view === 'full' ? full : full * (4 / full) ** progress;
      assert(Math.abs(frame.zoom - zoom) < 1e-8, 'Unexpected camera path');
    }
    if (playing) assert(frames.some(f => f.trafficDraws), 'Missing live traffic');
    if (view === 'zoom') assert(frames.some(f => f.draws), 'Missing map draws');
  }
}

function report(trial) {
  const { view, playing, frames, tick, endTick, width, height, maximumHz } = trial;
  const values = key => frames.map(f => f[key]);
  const sum = key => values(key).reduce((a, b) => a + b, 0);
  const vehicles = values('vehicles');
  console.log(view, playing ? 'Normal' : 'paused', width, 'x', height, maximumHz, 'Hz maximum',
    'thermal', trial.thermal, '→', trial.endThermal, 'low power', trial.lowPower, '→', trial.endLowPower);
  console.log(' ', frames.length, 'wake intervals,', sum('updates'), 'updates,', sum('draws'), 'map draws,',
    sum('trafficDraws'), 'traffic draws,', Math.min(...vehicles), 'to', Math.max(...vehicles), 'vehicles,',
    tick, '→', endTick, ((endTick - tick) * 1000 / sum('intervalMs')).toFixed(2), 'ticks/s');
  for (const key of ['scheduledMs', 'intervalMs', 'cameraMs', 'staticMs', 'drawMs', 'cpuMs',
    'trafficMs', 'trafficCpuMs']) {
    if (key === 'cameraMs' && view !== 'zoom') continue;
    const samples = frames.filter(f => {
      if (key.startsWith('traffic')) return f.trafficDraws;
      if (['staticMs', 'drawMs', 'cpuMs'].includes(key)) return f.draws;
      return true;
    });
    const data = stats(samples.map(f => f[key]));
    if (data) console.log(' ', key, 'n', samples.length, 'p50/95/99/max',
      data.times.map(t => t.toFixed(2)).join('/'), 'over 8.33/16.67/33.33/50 ms', data.over.join('/'));
  }
}

if (import.meta.main) {
  assert(process.argv.length > 2, 'Pass one or more phone.json files');
  for (const file of process.argv.slice(2)) {
    const run = JSON.parse(readFileSync(file, 'utf8'));
    validate(run);
    console.log(file, '— app timings only. See Instruments for presented frames and hitches.');
    run.forEach(report);
  }
}
