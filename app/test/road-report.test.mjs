import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
globalThis.window = { matchMedia: () => ({ matches: false }) };
const { module: { roadReport } } = await runnerImport('./src/progress/road-report.ts', { root, configFile: false });

test('daily evidence prioritises repairs and rechecks the peak before opening lanes', () => {
  let panel;
  globalThis.document = {
    createElement: () => ({
      children: [],
      append(...nodes) { this.children.push(...nodes); },
      focus() {},
      scrollIntoView() {},
    }),
    querySelector: () => ({ hidden: false, click() {}, after(node) { panel = node; } }),
  };
  const report = {
    recent: true,
    repair: { matched: 4, used: 2, used_faster: 1, missing: 3, slower: 1, new: 2, unmatched: 0 },
    peak: { day: 1, time: '08:00', queue: 8, x: 10, y: 30, node: 5, approach: 'north', exit: 'east', lane: 1 },
    loads: 2,
  };
  const sim = {
    road_report: () => JSON.stringify(report),
    road_drawing: () => false,
    commute_change: () => '4 repeat commutes',
  };
  const locations = [];
  const roads = roadReport(sim, () => {}, (...args) => locations.push(args));
  assert.equal(roads.daily(), 'Townwide · 4 repeat commutes. 2 of 4 drove on the edited roads.');
  roads.show();
  assert.match(panel.children[1].textContent, /3 missing/);
  assert.match(panel.children[1].textContent, /next shift/);
  assert.match(panel.children[2].textContent, /2 of 4/);
  const latest = panel.children[4];
  latest.onclick();
  report.peak.node = null;
  latest.onclick();
  assert.deepEqual(locations, [[10, 30, 5], [10, 30, undefined]]);
  report.recent = false;
  assert.match(roads.daily(), /08:00 · 8 queued/);
  report.peak = null;
  assert.equal(roads.daily(), '2 loads delivered today.');
});
