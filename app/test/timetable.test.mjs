import test from 'node:test';
import assert from 'node:assert/strict';
import { dailyCost, departures, gap, periodAt, resumes } from '../src/transit/timetable.ts';

test('overnight service wraps and bills bus hours at the full-day rate', () => {
  const periods = [[6, 3], [10, 1], [16, 3], [20, 0]];
  assert.deepEqual([0, 5, 6, 10, 20, 23].map(h => periodAt(periods, h)), [3, 3, 0, 1, 3, 3]);
  assert.equal(dailyCost(periods, 3, 60), 75);
  assert.equal(dailyCost([], 3, 60), 180);
  assert.equal(gap(24, 3, 10), 10);
  assert.equal(gap(24, 0, 10), 0);
});

test('return trips disappear when the line closes before the turnaround', () => {
  const day = [[6, 2], [8, 0], [20, 0]];
  // A three-hour round trip, starting every 90 minutes.
  assert.deepEqual(departures(day, 30, 5, 0), [360, 450]);
  assert.deepEqual(departures(day, 30, 5, 15), [450]);
});

test('a slower period waits for a returning bus and respects the last departure', () => {
  const day = [[6, 2], [8, 1], [13, 0]];
  assert.deepEqual(departures(day, 30, 5, 0), [360, 450, 630]);
});

test('off duty service shows the next active period, even across midnight', () => {
  const periods = [[6, 3], [10, 0], [16, 1], [20, 0], [22, 0]];
  assert.equal(resumes(periods, 21), '06:00');
  assert.equal(resumes(periods, 5), '06:00');
  assert.equal(resumes(periods, 10), '16:00');
});
