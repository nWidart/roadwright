import './web.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';

const { compile, fade } = await import('./shader.mjs');
const { fragment } = await import('../../app/src/map/grass.ts');
const { noiseShader } = await import('../../app/src/map/noise.ts');
const { overlay } = await import('./tiles.mjs');
const { trees, vehicles } = await import('./shapes.mjs');

const near = (a, b, by) => assert(Math.abs(a - b) <= by, `${a} is not ${b}`);

test('a compiled shader gives the numbers of the shader', () => {
  const source = body => `${noiseShader} void main() { ${body} }`;
  const run = body => compile(source(body), { inputs: { zoom: [2] } })(3, 5);
  assert.deepEqual(run('gl_FragColor = vec4(world.yx, zoom, 1.);'), [5, 3, 2, 1]);
  assert.deepEqual(run('vec2 p = mat2(0., 1., -1., 0.) * world; gl_FragColor = vec4(p, 0., 1.);'), [-5, 3, 0, 1]);
  assert.deepEqual(run('float a = 1.; if (zoom > 3.) a = 9.; else { a += 1.; a *= 2.; } gl_FragColor = vec4(vec3(a), 1.);'),
    [4, 4, 4, 1]);
  assert.equal(run('if (world.x > 2.) discard; gl_FragColor = vec4(1.);'), null);
  const hash = ([x, y]) => {
    const fract = v => v - Math.floor(v);
    const a = [x * 0.1031, y * 0.1030, x * 0.0973].map(fract);
    const mixed = a.reduce((sum, v, i) => sum + v * (a[(i + 1) % 3] + 33.33), 0);
    const [p, q, r] = a.map(v => v + mixed);
    return fract((p + q) * r);
  };
  // In the middle of a cell the noise is the mean of its corners.
  const mean = [[3, 5], [4, 5], [3, 6], [4, 6]].map(hash).reduce((a, b) => a + b) / 4;
  near(run('gl_FragColor = vec4(mottling(world + 0.5));')[0], mean, 1e-12);
  assert.throws(() => run('gl_FragColor = refract(world);'), /no function refract/);
  assert.throws(() => compile(source('gl_FragColor = vec4(1.);'), { inputs: {}, set: { gone: 0 } }), /no variable gone/);
});

test('ground repeats without a seam and keeps its size', () => {
  const inputs = { zoom: [8] };
  const [tile, plain] = [1600, 0].map(tile => compile(fragment, { inputs, set: { fine: 0 }, tile }));
  let apart = 0;
  for (let i = 0; i < 200; i++) {
    const [x, y] = [i * 8, (i * 370) % 1600];
    const colour = tile(x, y);
    for (const [u, v] of [[1600, 0], [0, 1600], [-1600, 3200]]) {
      tile(x + u, y + v).forEach((part, k) => near(part, colour[k], 1e-6));
    }
    apart = Math.max(apart, Math.abs(colour[1] - plain(3, 3)[1]));
  }
  assert(apart > 0.02, 'the ground still has patches');
  assert.deepEqual(fade(fragment, 'mid'), [0.5, 1.6]);
});

test('an overlay gives back the ground it stands for', () => {
  const base = [0.66, 0.825, 0.475];
  for (const wanted of [[0.6, 0.75, 0.43], [0.7, 0.86, 0.5], [0.7, 0.8, 0.475]]) {
    const [r, g, b, alpha] = overlay(base, wanted);
    [r, g, b].forEach((part, i) => {
      assert(part > -1e-9 && part < 1 + 1e-9);
      near(base[i] + (part - base[i]) * alpha, wanted[i], 1e-9);
    });
  }
  assert.equal(overlay(base, base)[3], 0);
});

test('every class of vehicle keeps its size and every tree its radius', () => {
  const { kinds } = vehicles(4.5);
  assert.deepEqual(kinds.map(({ length, width }) => [length, width]), [[4.5, 1.9], [6.5, 2.15], [10.5, 2.35], [10, 2.4]]);
  for (const { length, width, looks } of kinds) {
    assert(looks.length && looks.every(({ far }) => far > 0));
    const boxes = looks[0].coats.flatMap(({ shapes }) => shapes.map(({ box }) => box));
    near(Math.min(...boxes.map(([x]) => x)), -length, 0.001);
    near(Math.max(...boxes.map(([x, , w]) => x + w)), 0, 0.001);
    near(Math.min(...boxes.map(([, y]) => y)), -width / 2, 0.001);
  }
  for (const { coats } of trees()) {
    const crown = coats[2].shapes[0].poly;
    near(Math.max(...crown.map(Math.abs)), 1, 0.05);
  }
});
