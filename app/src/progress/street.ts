import { Sim } from '../pkg/sim_wasm.js';

// Try a street beside the closest fertile field. Use the same placement,
// terrain and budget checks as the player without touching their undo stack.
export function suggestStreet(sim: Sim) {
  if (!sim.generated_play() || sim.city_level() !== 1 || sim.lanes().length) return;
  const terrain = sim.terrain();
  let nearest = Infinity, x = 0, y = 0;
  for (let i = 0; i < terrain.length;) {
    const kind = terrain[i], n = terrain[i + 2];
    i += 3;
    if (kind === 3) {
      let a = 0, b = 0;
      for (let j = 0; j < n; j++) {
        a += terrain[i + j * 2] / n;
        b += terrain[i + j * 2 + 1] / n;
      }
      if (Math.hypot(a, b) < nearest) {
        nearest = Math.hypot(a, b);
        x = Math.round(a) - 110;
        y = Math.round(b) + 20;
      }
    }
    i += n * 2;
  }
  if (!Number.isFinite(nearest)) return;
  const trial = Sim.load(sim.save());
  try {
    trial.set_generated_play(true);
    trial.set_road_lanes(1, 1);
    function draw(a: number, b: number, c: number, d: number) {
      trial.road_click(a, b, 4, false, true, 30 / 3.6);
      const built = trial.road_click(c, d, 4, false, true, 30 / 3.6);
      trial.road_stop();
      return built;
    }
    if (!draw(x - 175, y, x + 175, y)) return;
    const cost = sim.budget() - trial.budget();
    if (draw(x, y, x, y + 100) && trial.build_place(x + 110, y - 20, 9)) return { x, y, cost };
  } finally {
    trial.free();
  }
}
