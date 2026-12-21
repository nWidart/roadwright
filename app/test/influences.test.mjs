import assert from 'node:assert/strict';
import test from 'node:test';
import { drawInfluences, outlook } from '../src/tools/influences.ts';

test('air and noise use their own radii and mark exposure even on plots with no penalty', () => {
  const circles = [];
  const pen = {
    circle(x, y, radius) { circles.push([x, y, radius]); return this; },
    moveTo() { return this; }, lineTo() { return this; },
    stroke() { return this; }, fill() { return this; },
  };
  const site = new Float32Array([0, 0, 0, 24, 20, 1, 0.65, 0, 0, 0, 0.35, 0, 0, 0, 140, 0, 170, 120]);
  drawInfluences(pen, site, 1);
  assert.ok(circles.some(([x, y, r]) => x === 140 && y === 0 && r === 170));
  assert.ok(circles.some(([x, y, r]) => x === 140 && y === 0 && r === 120));
  const labels = outlook(site).map(chip => chip.text ?? chip);
  assert.deepEqual(labels, ['Est. satisfaction 65%', 'Air pollution', 'Workers −35']);
  site[0] = 30;
  assert.ok(outlook(site).some(chip => chip.text === 'Noise'));
  site[0] = -40;
  assert.deepEqual(outlook(site).map(chip => chip.text ?? chip), ['Est. satisfaction 65%', 'Workers −35']);
});

test('generated placement estimates noise before a home has recorded traffic', () => {
  const site = new Float32Array(14);
  site[13] = 0.1;
  assert.equal(outlook(site, true)[1].text, 'Est. noise −10');
  assert.equal(outlook(site)[1].text, 'Noise −10');
});

test('noise falls to zero exactly at the reach in generated towns', () => {
  const site = new Float32Array(18);
  site[14] = site[17] = 50;
  assert.equal(outlook(site, true).length, 1);
  assert.equal(outlook(site)[1].text, 'Noise');
});
