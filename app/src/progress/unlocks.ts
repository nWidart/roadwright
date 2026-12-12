import { road_type_count, road_type_name, type Sim } from '../pkg/sim_wasm.js';
import { LAYOUT_ITEMS, layoutUnlocksAt } from '../tools/layouts';

// The level grants road types. Each can also open several layouts.
export function unlockNames(sim: Sim, level: number, previous = level - 1) {
  const opens = (at: number) => previous < at && at <= level;
  const names: string[] = [];
  for (let road = 0; road < road_type_count(); road++) {
    if (opens(sim.road_type_unlocks_at(road))) names.push(road_type_name(road));
  }
  for (const item of LAYOUT_ITEMS) {
    if (opens(layoutUnlocksAt(sim, Number(item.value)))) names.push(item.name);
  }
  if (opens(sim.elevation_unlocks_at())) names.push('Raised roads');
  return names;
}
