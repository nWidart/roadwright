import assert from 'node:assert/strict';
import { builder } from './layout.mjs';

export const seed = 3733755443;

export const market = ([x, y]) => Math.floor(x / 25) === 3 && Math.floor(y / 25) === 0;
export const incoming = pairs => pairs.filter(([from, to]) => !market(from) && market(to)).length;

// The browser and the replay build the same two towns through ordinary edits.
export function developNetwork(town, regional, advance) {
  // The archived v25 web build predates the session flag.
  if (town.generated_play) assert(town.generated_play());
  assert(town.deck_enabled() && !town.free_build());
  const log = { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 };
  const layout = builder(town, seed, log);
  let built = 0;
  for (let day = 0; day < (regional ? 9 : 5); day++) {
    if (town.city_level() > built) layout.develop(built = town.city_level());
    advance(town);
  }
  const areas = [{ id: 1, name: 'Square', parent: 0, market: 1, cells: [[3, 0]] }];
  if (regional) {
    areas.push({ id: 2, name: 'West', parent: 0, market: 0, cells: [[-6, 0], [-5, 0], [-3, 0], [-2, 0]] });
    const stops = [...town.bus_stop(-140, 0, 30), ...town.bus_stop(80, 0, 35)];
    assert.equal(town.set_bus_service(0, stops, [4, 3, 11, 2, 16, 3, 23, 1], 5), 1);
  }
  assert.equal(town.set_areas(JSON.stringify(areas)), '');
  town.set_lights(town.junction_at(45, 0, 4), true);
  assert(town.has_lights(town.junction_at(45, 0, 4)));
  return log;
}
