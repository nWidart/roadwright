import assert from 'node:assert/strict';
import test from 'node:test';
import { hamlet, report } from './hamlet.mjs';
import { layers } from '../src/map/overlay-bands.ts';

test('map readings have drawable shapes and leave the inspector alone across overlays', () => {
  const sim = hamlet('branch');
  const selected = report(sim);
  function check(raw, kind) {
    const tip = JSON.parse(raw);
    assert.equal(tip.kind, kind);
    for (const text of [tip.title, tip.detail, tip.status]) assert.ok(text.trim());
    assert.match(tip.tone, /^(neutral|good|warn|bad)$/);
    assert.ok(tip.line.every(Number.isFinite));
    assert.equal(tip.line.length % 2, 0);
    if (kind === 'junction') assert.equal(tip.line.length, 2);
    else assert.ok(tip.line.length >= (kind === 'building' ? 6 : 4));
    if (kind === 'road') assert.ok(tip.width > 0);
  }
  for (const layer of ['none', ...Object.keys(layers)]) {
    check(sim.building_hover(175, 440, layer), 'building');
    check(sim.street_hover(140, 425, 3, layer), 'road');
    check(sim.street_hover(265, 425, 3, layer), 'junction');
    assert.equal(sim.street_hover(300, 300, 3, layer), '');
    assert.equal(sim.building_hover(300, 300, layer), '');
    assert.deepEqual(JSON.parse(sim.inspect_building()), selected);
  }
  sim.free();
});
