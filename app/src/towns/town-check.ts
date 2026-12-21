// Run a file in its own copy of the simulation. A town that traps while
// loading or stepping must never stop the player's game or its autosave.
import init, { Sim, starting_budget } from '../pkg/sim_wasm.js';
import { tuneAll } from '../tuning';

const ready = init().then(() => tuneAll());

self.onmessage = async ({ data }) => {
  try {
    await ready;
    const sim = Sim.load(data.preview ?? data.game);
    sim.set_generated_play(!!data.generated);
    // Bundled towns were built with earlier rewards. Give only a fresh
    // playtest copy the current starting budget, before the trial run.
    if (data.playtest) sim.add_budget(starting_budget() - sim.budget());
    if (data.preview) {
      self.postMessage({ scenario: sim.scenario_name() });
      sim.free();
      return;
    }
    const [people, level] = sim.glance();
    const clock = sim.clock();
    const playtest = data.playtest ? { game: sim.save(), cash: sim.budget() } : undefined;
    for (let step = 0; step < 50; step++) sim.step();
    self.postMessage({ people, level, clock, playtest, scenario: sim.scenario_name() });
    sim.free();
  } catch {
    self.postMessage(null);
  }
};
