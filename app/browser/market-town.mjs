import { Sim } from '../test/hamlet.mjs';
import { steps_per_day } from '../src/pkg/sim_wasm.js';
import { developNetwork, seed } from '../../tools/landscape/network-start.mjs';

export function marketTown() {
  const town = Sim.generated(seed);
  try {
    town.set_generated_play(true);
    const day = steps_per_day();
    developNetwork(town, true, sim => {
      for (let tick = 0; tick < day; tick++) sim.step();
    });
    return town;
  } catch (error) {
    town.free();
    throw error;
  }
}

export function marketSave(town, bytes = town.save()) {
  return JSON.stringify({ map: seed, camera: { x: 45, y: 0, zoom: 1.5 },
    people: town.glance()[0], game: Buffer.from(bytes).toString('base64') });
}
