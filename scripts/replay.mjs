// Run after the app build. Compare the whole save, including drivers' memories.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { initSync, Sim, steps_per_day } from '../app/src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const dir = mkdtempSync(join(tmpdir(), 'roadwright-replay-'));
const native = name => readFileSync(join(dir, name));

function check(game, name) {
  if (!native(name).equals(game.save())) throw Error('Native and WASM saves differ at ' + name);
}

try {
  execFileSync('cargo', ['run', '--profile', 'test', '-p', 'sim', '--example', 'replay', '--', dir],
    { stdio: 'inherit' });
  const game = Sim.load(native('day-0'));
  check(game, 'day-0');
  for (let day = 1; day <= 16; day++) {
    for (let i = 0; i < steps_per_day(); i++) game.step();
    check(game, 'day-' + day);
  }
  game.free();
  for (let seed = 0; seed < 32; seed++) {
    const map = Sim.made_up(seed);
    check(map, 'seed-' + seed);
    map.free();
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
