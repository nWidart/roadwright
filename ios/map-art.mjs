// Bake the web game's flat map art for both phones into one folder:
// `art.json` with colours, shapes and the list of ground pictures,
// `lots.json` with every look of every building, and the pictures.
// docs/native-handoff.md says how to draw them.
//
// Everything comes from running the web map's own code, so a change to how
// the web looks reaches the phones when they are built again. It needs only
// Node and the WebAssembly build. Give the folder to write to.
import './art/web.mjs';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const { initSync, lane_width, model_smaller_sizes, pavement, road_type_count, road_type_speed, vehicle_length } = await import('../app/src/pkg/sim_wasm.js');
const { readCatalogue } = await import('../app/src/map/buildings.ts');
const { ground } = await import('./art/tiles.mjs');
const { lots } = await import('./art/lots.mjs');
const shapes = await import('./art/shapes.mjs');

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const folder = process.argv[2];
if (!folder) throw new Error('usage: node ios/map-art.mjs <folder>');
// Start clean, so that a picture nobody draws any more is not shipped.
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });

const speeds = [...new Set(Array.from({ length: road_type_count() }, (_, road) => road_type_speed(road)))]
  .sort((a, b) => a - b);
const { kinds, files } = ground();
for (const [name, data] of Object.entries(files)) writeFileSync(join(folder, name), data);
writeFileSync(join(folder, 'art.json'), JSON.stringify({
  colours: shapes.colours(),
  ground: kinds,
  roads: shapes.roads(speeds, lane_width()),
  trees: shapes.trees(),
  vehicles: shapes.vehicles(vehicle_length()),
  shelters: shapes.shelters(),
  signs: { giveWay: shapes.giveWay() },
}));
writeFileSync(join(folder, 'lots.json'), JSON.stringify(lots(readCatalogue(), pavement(), model_smaller_sizes)));
