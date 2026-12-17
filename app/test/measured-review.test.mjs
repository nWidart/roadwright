import test from 'node:test';
import assert from 'node:assert/strict';
import { frames, queues, compare, trafficReport, saveReport } from '../../tools/measured-report.mjs';

test('frame percentiles never include the gap between samples from separate runs', () => {
  const result = frames([[0, 10, 30], [500, 550, 610]]);
  assert.deepEqual(result, [4, 20, 60, 60, 25]);
  assert.throws(() => frames([[1]]));
  assert.throws(() => frames([[10, 9]]));
});

test('a jam must persist on the same lane, including across day boundaries', () => {
  const sample = queues();
  assert.equal(sample([30, 0]), 1);
  assert.equal(sample([0, 31]), 1);
  assert.equal(sample([0, 30]), 2);
  assert.equal(sample([0, 29]), 0);
});

test('show direction, flat series and missing measurements honestly', () => {
  assert.match(compare([2, 2], [3, 3]), /\+1\.00/);
  assert.doesNotMatch(compare([0], [0]), /NaN|Infinity/);
  assert.throws(() => compare([1], [1, 2]));
  assert.throws(() => compare([], []));
  assert.throws(() => compare([NaN], [1]));
});

test('distinguish failed and untested save paths', () => {
  const html = saveReport({ Replay: 'Failed', Swift: 'Not run' });
  assert.match(html, /Failed/);
  assert.match(html, /Not run/);
  assert.doesNotMatch(html, /Passed/);
});

test('hourly flow compares only matching days with completed drives', () => {
  const town = flow => Array.from({ length: 50 }, () => ({
    people: 1, drive: 2, happiness: 80, workers: 1, deliveries: 0, rides: 0,
    flow, delay: 0, jam: 0, hourly: Array(24).fill(flow),
  }));
  const base = town(80), branch = town(90);
  base[0].hourly[8] = null;
  branch[0].hourly[8] = 0;
  const html = trafficReport(base, branch);
  assert.match(html, /8:00<\/td><td>80.00 → 90.00 .*?<td>49\/50/);
  assert.throws(() => trafficReport(base.slice(1), branch));
});
