// Bake the game's top-down lots into Xcode images. No renderer or browser
// is needed on the build machine or in the app.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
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
const info = { version: 1, author: 'xcode' };
mkdirSync(root, { recursive: true });
writeFileSync(root + '/Contents.json', JSON.stringify({ info }));

for (const [model, { width, depth }] of catalogue.entries()) {
  // Fills sends a run of polygons followed by their colour. Keep the
  // drawing order, including shadows. The entrance faces down.
  let paths = '';
  let shapes = '';
  const drawing = {
    clear() {},
    poly(points) {
      assert(points.length >= 6 && points.every(Number.isFinite));
      shapes += `<polygon points="${points.map(x => x.toFixed(3)).join(' ')}"/>`;
    },
    fill({ color, alpha }) {
      paths += `<g fill="#${color.toString(16).padStart(6, '0')}" fill-opacity="${alpha}">${shapes}</g>\n`;
      shapes = '';
    },
  };
  const plot = new Float32Array([0, 0, Math.PI / 2, model, width, depth]);
  drawBuildings(drawing, drawing, plot, catalogue, 0);
  assert(paths && !shapes);
  const w = width + 2, h = depth + 2;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w * 4}" height="${h * 4}" viewBox="${-w / 2} ${-h / 2} ${w} ${h}">\n${paths}</svg>`;
  const dir = `${root}/lot-${model}.imageset`;
  mkdirSync(dir, { recursive: true });
  writeFileSync(dir + '/lot.svg', svg);
  writeFileSync(dir + '/Contents.json', JSON.stringify({ info, images: [{ idiom: 'universal', filename: 'lot.svg' }] }));
}
