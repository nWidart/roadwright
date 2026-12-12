import assert from 'node:assert/strict';
import test from 'node:test';
import { createEnvironment } from '../src/audio/environment.ts';

const view = { left: -100, right: 100, top: -50, bottom: 50 };
const empty = new Float32Array();
const river = [2, 60, 2, 0, -600, 0, 600];
const car = (pace = 1, x = 0, y = 0) => [x, y, x - pace, y, 0, pace, 2, 0, 0];
const traffic = new Float32Array(Array.from({ length: 5600 }, () => car()).flat());

// Run the synthesis in Node. Record the destinations and targets of Web Audio ramps.
function setup(terrain = empty, random, street) {
  const sources = [];
  const param = () => ({
    value: 1,
    setTargetAtTime(value, at, seconds) {
      assert.ok(Number.isFinite(value) && seconds > 0);
      assert.equal(at, context.currentTime);
      this.value = value;
    },
  });
  const node = () => ({
    connect(to) { return this.to = to; },
    disconnect() { this.to = undefined; },
  });
  const context = {
    currentTime: 0,
    createGain: () => ({ ...node(), gain: param() }),
    createBuffer(channels, length, sampleRate) {
      const data = Array.from({ length: channels }, () => new Float32Array(length));
      return { getChannelData: ch => data[ch], duration: length / sampleRate, sampleRate };
    },
    createBufferSource: () => ({
      ...node(), playbackRate: param(),
      start() { sources.push(this); },
      stop() { this.stopped = true; },
    }),
  };
  const output = {};
  const env = createEnvironment(context, output, terrain, street, random);
  function update(frame = empty, zoom = 4, paused = false, hour = 12, bounds = view, stride = 9, plots = []) {
    env.update(frame, stride, bounds, zoom, paused, hour, plots);
  }
  return { ...env, update, context, sources, output };
}

function rms(samples) {
  let sum = 0;
  for (const sample of samples) sum += sample * sample;
  return Math.sqrt(sum / samples.length);
}

test('water follows the bank, including long river spans and the closing edge of a lake', () => {
  const terrain = new Float32Array([
    1, 0, 3, 450, 0, 530, 120, 450, 140,
    3, 0, 3, 450, 0, 480, 40, 510, 80,
    ...river, 0, 0, 4, 900, -400, 1800, -400, 1800, 400, 900, 400,
  ]);
  const { update, sources } = setup(terrain);
  terrain.fill(0);
  function level(x) {
    update(empty, 4, false, 12, { ...view, left: x - 100, right: x + 100 });
    return sources.filter(s => s.to.gain.value > 0).length;
  }
  assert.equal(level(450), 1); // Wind alone.
  const water = sources.filter(s => !s.to.gain.value);
  assert.equal(level(0), 2);
  const stream = water.find(s => s.to.gain.value > 0);
  const full = stream.to.gain.value;
  const sound = rms(stream.buffer.getChannelData(0)) * full;
  assert.ok(sound > 0.0027 && sound < 0.004, String(sound));
  level(30);
  assert.equal(stream.to.gain.value, full);
  level(100);
  assert.ok(stream.to.gain.value > 0 && stream.to.gain.value < full);
  assert.equal(level(880), 2);
  assert.equal(level(1350), 2);
});

test('one road layer responds to visible pace and zoom and fades on pause', () => {
  const { update, sources, output } = setup();
  update(new Float32Array([...car(0), ...car(1, -101), ...car(1, 0, 51)]));
  const quiet = sources.filter(s => s.to.gain.value === 0);
  update(new Float32Array([...car(0), 0, ...car(0.3), 0]), 4, false, 12, view, 10);
  const road = quiet.find(s => s.to.gain.value > 0);
  assert.ok(road && road.to.to === output);
  const slow = road.to.gain.value;
  update(new Float32Array(car()));
  assert.ok(road.to.gain.value > slow);
  update(traffic, 0.2);
  const far = road.to.gain.value;
  update(traffic);
  assert.ok(far > 0 && road.to.gain.value > far);
  assert.ok(sources.length <= 3);
  for (const channel of [0, 1]) {
    const level = rms(road.buffer.getChannelData(channel)) * road.to.gain.value;
    assert.ok(level > 0.003 && level < 0.005, String(level));
  }
  update(traffic, 4, true);
  assert.equal(road.to.gain.value, 0);
});

test('passes use audio time, cross the stereo field and stop with the environment', () => {
  const { update, sources, context, stop } = setup();
  context.currentTime = 100;
  update(traffic, 4, true);
  update(traffic, 0.2);
  assert.ok(sources.every(s => s.loop));
  update(traffic);
  assert.ok(sources.every(s => s.loop));
  context.currentTime += 100;
  for (let i = 0; i < 50; i++) update(traffic);
  const passes = sources.filter(s => !s.loop);
  assert.equal(passes.length, 1);
  const [left, right] = [0, 1].map(ch => passes[0].buffer.getChannelData(ch));
  const balance = (a, b) => rms(left.subarray(a, b)) - rms(right.subarray(a, b));
  assert.ok(balance(0, left.length / 2) * balance(left.length / 2) < 0);
  passes[0].onended();
  assert.equal(passes[0].to, undefined);
  context.currentTime += 100;
  update(traffic);
  assert.equal(sources.filter(s => !s.loop).length, 2);
  const gains = sources.map(s => s.to).filter(Boolean);
  stop();
  stop();
  context.currentTime += 100;
  update(traffic);
  assert.ok(sources.every(s => !s.to && (s.stopped || s === passes[0])));
  assert.ok(gains.every(g => !g.to));
});

test('quiet countryside has rare daytime birds and higher evening crickets', () => {
  const { update, sources, context } = setup();
  function call(hour) {
    context.currentTime += 120;
    for (let i = 0; i < 100; i++) update(empty, 3, false, hour);
    const sound = sources.at(-1);
    assert.ok(!sound.loop);
    const samples = sound.buffer.getChannelData(0);
    let crossings = 0, active = 0;
    for (let i = 1; i < samples.length; i++) {
      if (samples[i] > 0 && samples[i - 1] <= 0) crossings++;
      if (samples[i] !== 0) active++;
    }
    return crossings * sound.buffer.sampleRate / active;
  }
  const bird = call(12);
  assert.ok(bird > 1700 && bird < 3000);
  assert.ok(call(21) > 3200);
  assert.equal(sources.filter(s => !s.loop).length, 2);
});

test('street details share the same quiet intervals as traffic and wildlife', () => {
  let visits = 0;
  const { update, sources, context } = setup(empty, () => 0, () => { visits++; return true; });
  context.currentTime = 100;
  update(traffic, 3, true);
  update(traffic, 3);
  assert.equal(visits, 0);
  context.currentTime += 100;
  update(empty, 3, false, 23);
  assert.equal(visits, 0);
  context.currentTime += 100;
  update(traffic, 3);
  assert.equal(visits, 1);
  context.currentTime += 30;
  update(empty, 3);
  assert.equal(sources.filter(s => !s.loop).length, 1);
  assert.equal(visits, 1);
});

test('a quiet patch inside a built-up town is not open countryside', () => {
  const { update, sources, context } = setup();
  const blocks = Array.from({ length: 10 }, (_, i) => ({
    left: i * 6, right: i * 6 + 5, top: 0, bottom: 10,
  }));
  context.currentTime = 100;
  update(empty, 4, false, 12, view, 9, blocks);
  assert.ok(sources.every(s => s.loop));
  context.currentTime += 100;
  update(empty, 4, false, 12, { ...view, left: 500, right: 700 }, 9, blocks);
  assert.ok(!sources.at(-1).loop);
});
