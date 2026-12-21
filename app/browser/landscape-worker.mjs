import { Sim } from '../src/pkg/sim_wasm.js';
import '../src/driving-worker';

// Identical driving decisions alone cannot prove which rules the worker ran.
const plan = Sim.prototype.plan_step;
Sim.prototype.plan_step = function () {
  self.postMessage({ generated: this.generated_play() });
  return plan.call(this);
};
