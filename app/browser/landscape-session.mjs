import init, { Sim } from '../src/pkg/sim_wasm.js';
import { tuneAll } from '../src/tuning';
import { townFile } from '../src/towns/file';
import { startTown } from '../src/towns/session';
import { activeName, openedWell } from '../src/towns/keep';
import { builder } from '../../tools/landscape/layout.mjs';

export async function inspect() {
  await init();
  tuneAll();
  const session = await startTown();
  const { sim, opened } = session;
  if (location.search === '?seed=3733755443') {
    builder(sim, 3733755443, { roads: 0, buildings: 0, refusedSites: 0, tiles: 0 }).develop(1);
    for (let tick = 0; tick < 600 && !sim.vehicle_count(); tick++) sim.step();
    if (!sim.vehicle_count()) throw Error('No traffic in the opening');
    window.fixture = townFile({
      map: 3733755443, game: sim.save(), people: sim.glance()[0], camera: null,
    }, 'Opening');
  }
  const opening = activeName === 'Opening' || activeName === 'Restored';
  if (opening && (!sim.vehicle_count() || opened?.town.map !== 3733755443))
    throw Error('Opening traffic or map lost');
  if (opened && !opening && opened.town.map !== 0) throw Error('Seed zero lost on reload');
  await verifyWorker(sim);
  openedWell();
  if (opened) session.setupSaving(() => null, () => {}, () => '');
  return {
    generated: sim.generated_play(), scenario: sim.scenario_name(),
    free: sim.free_build(), name: activeName,
  };
}

async function verifyWorker(sim) {
  const worker = new Worker('/browser/landscape-worker.mjs', { type: 'module' });
  const save = sim.save();
  const generated = sim.generated_play();
  const copy = Sim.load(save);
  const direct = Sim.load(save);
  try {
    if (copy.generated_play()) throw Error('Session flag persisted');
    copy.set_generated_play(generated);
    direct.set_generated_play(generated);
    const revision = copy.edit_revision();
    await new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(Error('Driving worker timed out')), 5000);
      let index = 0, scopes = 0;
      worker.onerror = event => reject(Error(event.message));
      worker.onmessage = ({ data }) => {
        if (data?.generated !== undefined) {
          scopes++;
          if (data.generated !== generated) reject(Error('Worker scope differs'));
          return;
        }
        if (scopes !== index + 1 || data?.revision !== revision || data.index !== index ||
            !copy.follow_step(revision, data.choices)) {
          reject(Error('Invalid driving plan at ' + index));
          return;
        }
        direct.step();
        if (++index === 6) worker.postMessage({ revision, index, count: 6 });
        if (index === 12) {
          clearTimeout(timeout);
          resolve();
        }
      };
      worker.postMessage({ revision, index, save, generated, count: 6 }, [save.buffer]);
    });
    const expected = direct.save();
    const actual = copy.save();
    if (actual.length !== expected.length || actual.some((value, i) => value !== expected[i]))
      throw Error('Worker and direct saves differ');
  } finally {
    worker.terminate();
    copy.free();
    direct.free();
  }
}
