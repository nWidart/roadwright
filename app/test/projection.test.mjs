import test from 'node:test';
import assert from 'node:assert/strict';
import { Projection, ISO } from '../src/map/projection.ts';

test('isometric axes have equal length and vertical edges stay vertical', () => {
  const view = new Projection(Math.PI / 4, ISO);
  const x = view.project(1, 0), y = view.project(0, 1);
  assert.ok(Math.abs(Math.hypot(...x) - Math.hypot(...y)) < 1e-8);
  assert.ok(Math.abs(Math.hypot(...x) - view.rise) < 1e-8);
  assert.ok(Math.abs(x[0] + y[0]) < 1e-8);
});

test('screen picking and the visible bounds work through a full turn', () => {
  for (const elevation of [ISO, Math.PI / 2, 0.48]) {
    for (let i = 0; i < 16; ++i) {
      const view = new Projection(i * Math.PI / 8, elevation);
      const rect = view.groundBounds(-50, -30, 140, 80);
      for (const x of [-50, 140]) for (const y of [-30, 80]) {
        const [u, v] = view.ground(x, y);
        const [a, b] = view.project(u, v);
        assert.ok(Math.hypot(a - x, b - y) < 1e-8);
        assert.ok(u >= rect.left && u <= rect.right && v >= rect.top && v <= rect.bottom);
      }
    }
  }
});

test('picking a roof returns its plot even over a taller-looking distant neighbour', async () => {
  const { hitHeight } = await import('../src/map/picking.ts');
  const view = new Projection(Math.PI / 2, Math.PI / 4);
  const triangle = [0, 0, 10, 4, 0, 10, 0, 4, 10];
  assert.equal(hitHeight(triangle, [0, 1, 2], 0, 3, -9, 1, view), 10);
  assert.equal(hitHeight(triangle, [0, 1, 2], 0, 3, 1, 1, view), 0);
  assert.equal(hitHeight(triangle, [0, 1, 2], 0, 3, -7, 3, view), 0);
});
