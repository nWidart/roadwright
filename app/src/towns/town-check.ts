// Run a file in its own copy of the simulation. A town that traps while
// loading or stepping must never stop the player's game or its autosave.
import init, { Sim } from '../pkg/sim_wasm.js';
import { tuneAll } from '../tuning';

self.onmessage = async ({ data }) => {
  try {
    await init();
    tuneAll();
    const sim = Sim.load(data);
    const [people, level] = sim.glance();
    const clock = sim.clock();
    for (let step = 0; step < 50; step++) sim.step();
    self.postMessage({ people, level, clock });
  } catch {
    self.postMessage(null);
  }
};
