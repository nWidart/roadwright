import init, { Sim } from './pkg/sim_wasm.js';
import { tuneAll } from './tuning';
import type { Request, Reply } from './steps';

const ready = init().then(tuneAll);
let sim: Sim | undefined;

self.onmessage = async ({ data }: MessageEvent<Request>) => {
  try {
    await ready;
    if (data.save) {
      sim?.free();
      sim = Sim.load(data.save);
      sim.set_generated_play(!!data.generated);
    }
    if (!sim) throw Error('Missing town');
    for (let i = 0; i < data.count; i++) {
      const choices = sim.plan_step();
      const reply: Reply = { revision: data.revision, index: data.index + i, choices };
      self.postMessage(reply, { transfer: [choices.buffer] });
    }
  } catch {
    self.postMessage(null);
  }
};
