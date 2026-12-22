// Bake the web game's buildings into the files named on the command line: the
// solid shapes of the 3D view in Orbit.json, or the top-down lots in any
// other file. No renderer or browser is needed on the build machine or in
// the app.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import './art/web.mjs';
import { initSync } from '../app/src/pkg/sim_wasm.js';

const { drawBuildings, readCatalogue } = await import('../app/src/map/buildings.ts');
initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const catalogue = readCatalogue();

// One lot per model, in catalogue order. Each fill is a colour and the
// polygons it paints, as x and y pairs in metres from the middle of the lot.
const lots = () => catalogue.map(({ width, depth }, model) => {
  // Fills sends a run of polygons followed by their colour. Keep the
  // drawing order, including shadows. The entrance faces down.
  const fills = [];
  let polygons = [];
  const drawing = {
    clear() {},
    poly(points) {
      assert(points.length >= 6 && points.every(Number.isFinite));
      polygons.push(points.map(x => x.toFixed(3)));
    },
    fill({ color, alpha }) {
      fills.push({ color, alpha, polygons });
      polygons = [];
    },
  };
  const plot = new Float32Array([0, 0, Math.PI / 2, model, width, depth]);
  drawBuildings(drawing, drawing, plot, catalogue, 0);
  assert(fills.length && !polygons.length);
  return { width, depth, fills };
});

for (const path of process.argv.slice(2)) {
  if (path.endsWith('Orbit.json')) {
    const { bakeOrbit } = await import('./orbit.mjs');
    bakeOrbit(path, catalogue);
    continue;
  }
  // Android draws the polygons itself, so it wants them as numbers. The
  // coordinates are the only strings in a lot.
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, JSON.stringify(lots(), (key, value) => typeof value === 'string' ? Number(value) : value));
}
