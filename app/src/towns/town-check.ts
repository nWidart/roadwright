// Run a file in its own copy of the simulation. A town that traps while
// loading or stepping must never stop the player's game or its autosave.
import init, { Sim } from '../pkg/sim_wasm.js';
import { tuneAll } from '../tuning';

const ready = init().then(() => tuneAll());

self.onmessage = async ({ data }) => {
  try {
    await ready;
    const sim = Sim.load(data.preview ?? data);
    if (data.preview) {
      self.postMessage({ scenario: sim.scenario_name() });
      sim.free();
      return;
    }
    const [people, level] = sim.glance();
    const clock = sim.clock();
    for (let step = 0; step < 50; step++) sim.step();
    self.postMessage({ people, level, clock, scenario: sim.scenario_name() });
  } catch {
    self.postMessage(null);
  }
};
