import assert from 'node:assert/strict';
import test from 'node:test';
import { arrange, compositions } from '../src/audio/score-pieces.ts';
import { createScore, pieces } from '../src/audio/score.ts';

// Record Web Audio calls against a clock we can pause or jump forward.
function studio() {
  const sources = [];
  const output = {};
  const connected = new Set();
  function node() {
    return {
      connect(to) {
        if (to === output) connected.add(this);
        this.to = to;
        return to;
      },
      disconnect() { connected.delete(this); },
    };
  }
  const context = {
    currentTime: 30,
    sampleRate: 44100,
    createBuffer(channels, length, sampleRate) {
      const data = Array.from({ length: channels }, () => new Float32Array(length));
      return { sampleRate, duration: length / sampleRate, getChannelData: i => data[i] };
    },
    createGain: () => ({ ...node(), gain: { setTargetAtTime() {} } }),
    createStereoPanner: () => ({ ...node(), pan: {} }),
    createConvolver: node,
    createBufferSource() {
      return {
        ...node(),
        playbackRate: {},
        start(at) {
          this.at = at;
          this.ahead = at - context.currentTime;
          sources.push(this);
        },
        stop(at = context.currentTime) { this.until = at; },
      };
    },
  };
  const score = createScore(context, output);
  function frame(seconds) {
    context.currentTime = 30 + seconds;
    score.tick();
  }
  return { score, frame, sources, connected };
}

test('six slow pieces have different bass lines even without the optional parts', () => {
  assert.equal(pieces.length, 6);
  assert.equal(new Set(pieces.map(p => p.name)).size, 6);
  const bassLines = new Set();
  for (const piece of compositions) {
    assert.ok(piece.bpm >= 60 && piece.bpm <= 80);
    const bass = arrange(piece, 12).filter(n => n.midi < 50 && n.instrument === 'keys');
    assert.ok(bass.length >= 10);
    bassLines.add(bass.map(n => n.midi - bass[0].midi).join(','));
  }
  assert.equal(bassLines.size, 6);
});

test('both arrangements reuse samples and leave time for the room to fade', () => {
  const { score, frame, sources } = studio();
  for (const [index, { seconds }] of pieces.entries()) {
    assert.ok(seconds >= 75 && seconds <= 105);
    const counts = [];
    for (const people of [12, 5600]) {
      frame(0);
      score.start(index, people);
      const from = sources.length;
      for (let t = 0; t <= seconds + 10; t += 0.1) frame(t);
      const part = sources.slice(from);
      counts.push(part.length);
      assert.ok(part.length > 65 && part.length < seconds * 3);
      assert.ok(new Set(part.map(s => s.buffer)).size < 25);
      assert.ok(part.at(-1).at > 30 + seconds - 22);
      for (const s of part) {
        assert.ok(s.ahead >= 0 && s.ahead <= 0.5);
        assert.ok(s.to.gain.value > 0);
        assert.ok(Math.abs(s.to.to.pan.value) <= 1);
        assert.ok(s.until > s.at && s.until < 30 + seconds - 3);
        assert.ok(s.buffer.duration / s.playbackRate.value >= s.until - s.at);
      }
      score.stop();
    }
    assert.ok(counts[1] > counts[0]);
  }
});

test('River Bend keeps the opening roll and the pickup from the sketch', () => {
  assert.deepEqual(pieces[0], { name: 'River Bend', seconds: 96 });
  const { score, frame, sources } = studio();
  score.start(0, 12);
  for (let t = 0; t <= 12.5; t += 0.05) frame(t);
  const beats = [0, 0.18, 0.242, 0.304, 0.366, 1.5, 3, 3.79];
  const pitches = [38, 57, 61, 64, 66, 69, 73, 71];
  assert.equal(sources.length, beats.length);
  for (const [i, s] of sources.entries()) {
    assert.ok(Math.abs(s.at - (39 + beats[i] * 60 / 67)) < 0.02);
    // Check the actual waveform for the written pitch, including transposition.
    const samples = s.buffer.getChannelData(0);
    const hz = 440 * 2 ** ((pitches[i] - 69) / 12);
    const step = 2 * Math.PI * hz / (s.buffer.sampleRate * s.playbackRate.value);
    const n = Math.round(s.buffer.sampleRate * 0.25);
    let x = 0, y = 0;
    for (let j = 0; j < n; j++) {
      x += samples[j] * Math.sin(step * j);
      y += samples[j] * Math.cos(step * j);
    }
    assert.ok(Math.hypot(x, y) / n > 0.18);
  }
});

test('a paused clock adds nothing and a late frame skips missed phrases', () => {
  const { score, frame, sources, connected } = studio();
  score.start(0, 12);
  frame(8.95);
  const first = sources.length;
  assert.ok(first > 0);
  frame(8.95);
  assert.equal(sources.length, first);
  frame(50);
  assert.ok(sources.length < first + 10);
  frame(51.95);
  assert.ok(sources.some(s => s.at > 81.95));
  assert.ok(connected.size > 0);
  score.stop();
  assert.ok(sources.every(s => s.until <= 81.95));
  assert.equal(connected.size, 0);
  const stopped = sources.length;
  frame(65);
  assert.equal(sources.length, stopped);
  score.stop();
});

test('restarting during preparation or playback replaces the room and pending notes', () => {
  const { score, frame, sources, connected } = studio();
  score.start(1, 200);
  frame(0.1);
  score.start(0, 12);
  frame(5);
  assert.equal(sources.length, 0);
  frame(9);
  frame(9.15);
  assert.ok(sources.some(s => s.at < 39.15));
  assert.ok(sources.some(s => s.at > 39.15));
  const old = [...connected];
  score.start(2, 12);
  assert.ok(old.every(node => !connected.has(node)));
  assert.ok(sources.every(s => s.until === 39.15));
  const count = sources.length;
  frame(15.15);
  assert.ok(sources.length > count);
  score.stop();
});
