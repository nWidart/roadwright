// Bake the game's top-down lots: Xcode images for iOS, or one data file for
// Android when the path ends in .json. No renderer or browser is needed on
// the build machine or in the app.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { dirname } from 'node:path';
import { initSync } from '../app/src/pkg/sim_wasm.js';

// Resolve the web game's extensionless TypeScript imports in Node.
registerHooks({
  resolve(path, context, next) {
    return next(path.startsWith('.') && !/\.\w+$/.test(path) ? path + '.ts' : path, context);
  },
});
const { drawBuildings, readCatalogue } = await import('../app/src/map/buildings.ts');
initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const catalogue = readCatalogue();
const root = process.argv[2];

// One lot per model, in catalogue order. Each fill is a colour and the
// polygons it paints, as x and y pairs in metres from the middle of the lot.
const lots = catalogue.map(({ width, depth }, model) => {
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

if (root.endsWith('.json')) {
  // Android draws the polygons itself, so it wants them as numbers. The
  // coordinates are the only strings in a lot.
  mkdirSync(dirname(root), { recursive: true });
  writeFileSync(root, JSON.stringify(lots, (key, value) => typeof value === 'string' ? Number(value) : value));
} else {
  const info = { version: 1, author: 'xcode' };
  mkdirSync(root, { recursive: true });
  writeFileSync(root + '/Contents.json', JSON.stringify({ info }));
  for (const [model, { width, depth, fills }] of lots.entries()) {
    const paths = fills.map(({ color, alpha, polygons }) => {
      const shapes = polygons.map(points => `<polygon points="${points.join(' ')}"/>`).join('');
      return `<g fill="#${color.toString(16).padStart(6, '0')}" fill-opacity="${alpha}">${shapes}</g>\n`;
    }).join('');
    const w = width + 2, h = depth + 2;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w * 4}" height="${h * 4}" viewBox="${-w / 2} ${-h / 2} ${w} ${h}">\n${paths}</svg>`;
    const dir = `${root}/lot-${model}.imageset`;
    mkdirSync(dir, { recursive: true });
    writeFileSync(dir + '/lot.svg', svg);
    writeFileSync(dir + '/Contents.json', JSON.stringify({ info, images: [{ idiom: 'universal', filename: 'lot.svg' }] }));
  }
}

if (process.argv[3]) {
  const { bakeOrbit } = await import('./orbit.mjs');
  bakeOrbit(process.argv[3], catalogue);
}
