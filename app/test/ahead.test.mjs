import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { Steps } } = await runnerImport('./src/steps.ts', { root, configFile: false });

test('late steps, edits and worker errors always leave one advance per tick', () => {
  let tick = 0, revision = 0, used = 0, stopped = false;
  const requests = [];
  const worker = { postMessage: m => requests.push(m), terminate() { stopped = true; } };
  const sim = {
    vehicle_count: () => 1500,
    edit_revision: () => revision,
    generated_play: () => true,
    save: () => new Uint8Array([tick]),
    step() { tick++; },
    follow_step(r, bytes) {
      assert.equal(r, revision);
      assert.equal(bytes[0], tick);
      tick++;
      used++;
      return true;
    },
  };
  const steps = new Steps(sim, () => worker);
  const reply = (revision, index, state) =>
    worker.onmessage({ data: { revision, index, choices: new Uint8Array([state]) } });
  steps.advance();
  assert.equal(tick, 1);
  assert.equal(requests[0].save[0], 0);
  assert.equal(requests[0].generated, true);
  reply(0, 0, 0);
  reply(0, 1, 1);
  steps.advance();
  assert.equal(used, 1);
  reply(0, 2, 2);
  revision++;
  steps.advance();
  reply(0, 3, 3);
  assert.equal(used, 1);
  worker.onerror({ preventDefault() {} });
  assert(stopped);
  steps.advance();
  assert.equal(tick, 4);
  assert.equal(used, 1);
});

test('small towns and unavailable workers can run on their own', () => {
  let cars = 1, tick = 0, started = 0;
  const sim = { vehicle_count: () => cars, edit_revision: () => 0, step: () => tick++ };
  const steps = new Steps(sim, () => { started++; throw Error('unavailable'); });
  steps.advance();
  assert.equal(started, 0);
  cars = 5000;
  steps.advance();
  steps.advance();
  assert.equal(started, 1);
  assert.equal(tick, 3);
});

test('a series of edits sends one fresh snapshot after the last edit', () => {
  let tick = 0, revision = 0;
  const requests = [];
  const worker = { postMessage: m => requests.push(m), terminate() {} };
  const sim = {
    vehicle_count: () => 800,
    edit_revision: () => revision,
    generated_play: () => true,
    save: () => new Uint8Array([tick]),
    step() { tick++; },
    follow_step(r, bytes) {
      assert.equal(r, revision);
      assert.equal(bytes[0], tick);
      tick++;
      return true;
    },
  };
  const steps = new Steps(sim, () => worker);
  steps.advance();
  for (let i = 0; i < 10; i++) {
    revision++;
    steps.advance();
  }
  assert.equal(requests.length, 1);
  while (requests.length < 2 && tick < 25) steps.advance();
  assert.equal(requests[1].revision, revision);
  assert.equal(requests[1].generated, true);
  assert.equal(requests[1].save[0], tick - 1);
  worker.onmessage({ data: { revision, index: 1, choices: new Uint8Array([tick]) } });
  worker.onmessage({ data: { revision: 0, index: 1, choices: new Uint8Array([1]) } });
  steps.advance();
  assert.equal(requests.filter(r => r.save).length, 2);
});

test('a stalled worker cannot build up an unlimited queue', () => {
  let tick = 0, requests = 0, stopped = 0;
  const worker = { postMessage: () => requests++, terminate: () => stopped++ };
  const steps = new Steps({
    vehicle_count: () => 800,
    edit_revision: () => 0,
    generated_play: () => true,
    save: () => new Uint8Array(),
    step: () => tick++,
  }, () => worker);
  for (let i = 0; i < 100; i++) steps.advance();
  assert.equal(tick, 100);
  assert.equal(stopped, 1);
  assert(requests > 0 && requests < 100);
});
