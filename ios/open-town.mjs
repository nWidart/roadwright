import { Sim } from '../app/src/pkg/sim_wasm.js';
import { generatedPlay } from '../app/src/towns/file.ts';

// Open a town as the web session does. The map in its file says which rules
// it plays by. ios/roundtrip.mjs and scripts/interop.mjs check the phones with it.
export function openTown(town) {
  const sim = Sim.load(town.game);
  sim.set_generated_play(generatedPlay(town.map, false));
  return sim;
}
