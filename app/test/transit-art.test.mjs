import test from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const load = async name => (await runnerImport('./src/' + name + '.ts', { root, configFile: false })).module;

test('the city bus has two axles, windows and a pair of roof units', async () => {
  const { vehicleBody } = await load('map/vehicles');
  const { vertices } = vehicleBody(3, 10, 2.4);
  const side = [], vents = [];
  for (let i = 0; i < vertices.length; i += 3) {
    const [x,y,z] = vertices.slice(i, i + 3);
    if (y > 1.18 && z < 0.1) side.push(x);
    if (z > 3.15) vents.push(x);
  }
  assert.ok(side.some(x => x > -3) && side.some(x => x < -6));
  assert.ok(vents.some(x => x > -4) && vents.some(x => x < -6));
  assert.ok(vertices.some((v, i) => i % 3 === 2 && v > 1.5 && v < 2.5));
});

test('shelter, bench and queue follow either kerb and stay within the pavement', async () => {
  const { stopModel, waitingPeople } = await load('transit/stop-model');
  const { Faces } = await load('map/solids');
  for (const [u, v] of [[1, 0], [0, -1], [0.6, 0.8]]) {
    const site = { kerb: [27, -12], along: [u, v] };
    const station = new Faces();
    stopModel(station, site);
    assert.ok(station.vertices.some((z, i) => i % 3 === 2 && z > 2.7));
    const crowd = n => {
      const people = new Faces();
      waitingPeople(people, site, n);
      return people.vertices;
    };
    assert.equal(crowd(0).length, 0);
    assert.ok(crowd(6).length > crowd(1).length);
    assert.deepEqual(crowd(100), crowd(6));
    for (const points of [station.vertices, crowd(6)]) {
      for (let i = 0; i < points.length; i += 3) {
        const [x, y, z] = points.slice(i, i + 3);
        const along = (x - 27) * u + (y + 12) * v;
        const across = (y + 12) * u - (x - 27) * v;
        assert.ok(Math.abs(along) <= 4.301 && across <= 0.001 && across >= -2.501 && z >= 0);
      }
    }
  }
});
