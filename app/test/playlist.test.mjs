import test from 'node:test';
import assert from 'node:assert/strict';
import { playlist } from '../src/audio/playlist.ts';

const pieces = [75, 86, 90, 101, 82, 105].map((seconds, i) => ({ name: 'Piece ' + i, seconds }));
const epoch = 1800000000;
const people = () => 10;

test('occasional music leaves room for the town and never repeats within half an hour', () => {
  for (const roll of [0, 0.3, 0.999]) {
    const music = playlist(pieces, null, () => roll);
    const starts = [];
    const last = new Map();
    for (let second = 0; second < 7200; second++) {
      const now = epoch + second;
      const i = music.next(now, 'occasional', people);
      if (i === undefined) continue;
      const previous = starts.at(-1);
      const gap = previous ? now - previous.end : second;
      if (previous) {
        assert.ok(gap >= 180);
        if (starts.length < pieces.length) assert.ok(gap <= 360);
      } else assert.ok(gap >= 30 && gap <= 75);
      if (last.has(i)) assert.ok(now - last.get(i) >= 1800);
      last.set(i, now);
      starts.push({ i, end: now + pieces[i].seconds });
      if (starts.length % 6 === 0) assert.equal(new Set(starts.slice(-6).map(s => s.i)).size, 6);
    }
    assert.ok(starts.length >= 15 && starts.length <= 24);
  }
});

test('continuous plays back to back, regular leaves a shorter rest, off cancels the piece', () => {
  const music = playlist(pieces, null, () => 0);
  assert.equal(music.next(epoch, 'off', people), undefined);
  const i = music.next(epoch + 1, 'continuous', people);
  const end = epoch + 1 + pieces[i].seconds;
  assert.equal(music.next(end - 0.01, 'continuous', people), undefined);
  const j = music.next(end, 'continuous', people);
  assert.notEqual(i, j);
  const later = end + pieces[j].seconds;
  assert.equal(music.next(later - 1, 'regular', people), undefined);
  assert.equal(music.next(later + 59, 'regular', people), undefined);
  assert.ok(Number.isInteger(music.next(later + 60, 'regular', people)));
  assert.equal(music.next(later + 61, 'off', people), undefined);
  assert.ok(Number.isInteger(music.next(later + 62, 'continuous', people)));
});

test('a reload keeps the remaining pieces and the repeat limit even after changing frequency', () => {
  let music = playlist(pieces, null, () => 0);
  const heard = new Set();
  for (let i = 0; i < 6; i++) {
    heard.add(music.next(epoch + 110 * i, 'continuous', people));
    music = playlist(pieces, music.save(), () => 0);
  }
  assert.equal(heard.size, 6);
  assert.equal(music.next(epoch + 700, 'occasional', people), undefined);
  assert.equal(music.next(epoch + 1799, 'occasional', people), undefined);
  assert.equal(music.next(epoch + 1800, 'occasional', people), 0);
});

test('a larger town favours later pieces and damaged history never blocks playback', () => {
  for (const saved of ['bad', 'null', '{}', '[{"name":"Piece 0","at":1e45}]']) {
    const start = n => playlist(pieces, saved, () => 0.5).next(epoch, 'continuous', () => n);
    assert.ok(start(0) < start(5000));
  }
});

test('continuous avoids the last two pieces when the draw starts over', () => {
  const music = playlist(pieces, null, () => 0.999);
  const recent = [];
  for (let n = 0; n < 120; n++) {
    const index = music.next(epoch + 110 * n, 'continuous', people);
    assert.ok(Number.isInteger(index));
    assert.ok(!recent.slice(-2).includes(index));
    recent.push(index);
  }
});

test('a long suspension pauses the rest but writes the real start date for the next visit', () => {
  const music = playlist(pieces, null, () => 0);
  assert.equal(music.next(0, 'occasional', people, epoch), undefined);
  assert.equal(music.next(29, 'occasional', people, epoch + 3600), undefined);
  assert.equal(music.next(30, 'occasional', people, epoch + 3601), 0);
  assert.equal(JSON.parse(music.save())[0].at, epoch + 3601);
});
