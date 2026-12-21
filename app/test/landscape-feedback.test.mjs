import test from 'node:test';
import assert from 'node:assert/strict';
import { dailyResult } from '../src/transit/finance.ts';
import { waitEstimate } from '../src/transit/timetable.ts';

test('daily operating result includes deliveries and bus operations but excludes one-off cash changes', () => {
  const ledger = { deliveries: 18, funding: 0, fares: 0, costs: 0, grants: 600, letters: 20, roads: 30, purchases: 0 };
  assert.equal(dailyResult(221, 10, ledger), 229);
  assert.equal(dailyResult(10, 30, { ...ledger, funding: 5, fares: 3, costs: 12 }), -6);
  assert.equal(dailyResult(0, 0, null), 0);
});

test('estimated bus wait uses half the departure gap for active periods only', () => {
  assert.equal(waitEstimate(100, 1, 5, []), '5 h');
  assert.equal(waitEstimate(20, 4, 10, []), '30 min');
  assert.equal(waitEstimate(100, 4, 5, [[0, 0], [6, 4], [18, 2]]), '1 h 15 min–2 h 30 min');
  assert.equal(waitEstimate(100, 0, 5, [[0, 0]]), null);
});
