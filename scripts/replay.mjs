// Run after the app build. Compare the whole save, including drivers' memories.
// With a folder argument, compare the saves already in it, such as those an
// Android phone wrote (scripts/android-replay.sh), and leave the folder alone.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { initSync, Sim, steps_per_day } from '../app/src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const given = process.argv[2];
const dir = given ?? mkdtempSync(join(tmpdir(), 'roadwright-replay-'));
const native = name => readFileSync(join(dir, name));

function check(game, name) {
  if (!native(name).equals(game.save())) throw Error('Native and WASM saves differ at ' + name);
}

try {
  if (!given) {
    execFileSync('cargo', ['run', '--profile', 'test', '-p', 'sim', '--example', 'replay', '--', dir],
      { stdio: 'inherit' });
  }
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
  if (!given) rmSync(dir, { recursive: true, force: true });
}
