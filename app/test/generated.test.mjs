import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

test('generated web rules follow the session and stay out of save bytes', () => {
  for (const seed of [0, 0xffffffff]) {
    const sim = Sim.made_up(seed);
    const original = sim.save();
    assert.equal(sim.generated_play(), false);
    sim.set_generated_play(true);
    assert.equal(sim.generated_play(), true);
    assert.deepEqual(sim.save(), original);
    const loaded = Sim.load(original);
    assert.equal(loaded.generated_play(), false);
    loaded.set_generated_play(true);
    assert.equal(loaded.generated_play(), true);
    loaded.unlock_everything();
    assert.equal(loaded.generated_play(), false);
    loaded.free();
    sim.free();
  }
});

test('scenario saves reject generated rules even with incorrect map metadata', () => {
  for (const id of ['river', 'freight', 'peak']) {
    const sim = Sim.scenario(id);
    sim.set_generated_play(true);
    assert.equal(sim.generated_play(), false);
    sim.free();
  }
});

test('only numeric maps outside the sandbox request generated rules', async () => {
  const { runnerImport } = await import('vite');
  const { fileURLToPath } = await import('node:url');
  const root = fileURLToPath(new URL('../', import.meta.url));
  const { module: { generatedPlay } } = await runnerImport('./src/towns/file.ts', { root, configFile: false });
  assert.equal(generatedPlay(0, false), true);
  assert.equal(generatedPlay(17, false), true);
  assert.equal(generatedPlay('hamlet', false), false);
  assert.equal(generatedPlay(0, true), false);
});
