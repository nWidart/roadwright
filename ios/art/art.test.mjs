import './web.mjs';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const { compile, fade } = await import('./shader.mjs');
const { fragment } = await import('../../app/src/map/grass.ts');
const { noiseShader } = await import('../../app/src/map/noise.ts');
const { overlay, pictures } = await import('./tiles.mjs');
const { Graphics, filled } = await import('./pixi.mjs');
const { drawn, lights, lots } = await import('./lots.mjs');
const { fragment: field } = await import('../../app/src/map/fields.ts');
const { readCatalogue } = await import('../../app/src/map/buildings.ts');
const { initSync, model_smaller_sizes, pavement } = await import('../../app/src/pkg/sim_wasm.js');
const { giveWay, trees, vehicles } = await import('./shapes.mjs');

initSync({ module: readFileSync(new URL('../../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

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

test('the exporter stops at what it cannot bake', () => {
  const paint = 'gl_FragColor = vec4(float(shade(1.)));';
  const run = (body, more = paint) =>
    compile(`float shade(float x) { ${body} } void main() { ${more} }`, { inputs: { zoom: [2] } })(3, 5);
  assert.deepEqual(run('if (x > 2.) x = 4.; return x;'), [1, 1, 1, 1]);
  assert.throws(() => run('if (x > 0.) return 7.; return x;'), /return inside an if/);
  assert.throws(() => run('if (x > 0.) { x = 2.; } else { return 7.; } return x;'), /return inside an if/);
  assert.throws(() => run('return x; x = 2.;'), /return is not the last/);
  assert.throws(() => run('x = 2.;'), /gives nothing back/);
  assert.deepEqual(run('\n#ifdef DECK\n x = 9.;\n#endif\n return x;'), [1, 1, 1, 1]);
  assert.throws(() => run('\n#ifdef DECK\n x = 9.;\n#else\n x = 5.;\n#endif\n return x;'), /#/);
  assert.throws(() => run('\n#ifndef DECK\n x = 9.;\n#endif\n return x;'), /#/);
  assert.throws(() => run('\n#ifdef PHONE\n x = 9.;\n#endif\n return x;'), /#/);
  assert.throws(() => run('return x;', 'gl_FragColor = vec4(world.z);'), /no part z/);
  assert.throws(() => run('return x;', 'gl_FragColor = vec4(vec3(1.) * world, 1.);'), /sizes/);

  const box = () => new Graphics().rect(0, 0, 2, 1);
  assert.equal(filled(box().fill(0xff0000).coats)[0].fill, 0xff0000);
  assert.throws(() => filled(box().fill(1).stroke({ width: 1, color: 2 }).coats), /stroke/);
  assert.throws(() => box().fill({ color: 1, texture: {} }), /texture/);
  assert.throws(() => box().fill({ alpha: 0.5 }), /colour/);
  assert.throws(() => box().stroke({ color: 1 }), /width/);
});

test('a layer laid at its strength gives the ground of the browser', () => {
  const { 'field-close.png': { side, rgba } } = pictures().files;
  const plain = [0.465, 0.7, 0.36], metres = 40;
  const ease = (from, to, x) => { const t = Math.min(1, Math.max(0, (x - from) / (to - from))); return t * t * (3 - 2 * t); };
  for (const zoom of [5, 6.5, 8]) {
    const shade = compile(field, { inputs: { edge: [-10], zoom: [zoom] }, set: { broad: 0.5, clumps: 0 }, tile: metres });
    for (let i = 0; i < 4000; i++) {
      const [x, y] = [(i * 37) % side, (i * 101) % side];
      const wanted = shade((x + 0.5) * metres / side, (y + 0.5) * metres / side);
      const at = 4 * (y * side + x), alpha = rgba[at + 3] / 255 * ease(4, 9, zoom);
      for (const k of [0, 1, 2]) near(plain[k] + (rgba[at + k] / 255 - plain[k]) * alpha, wanted[k], 0.006);
    }
  }
});

test('a lot looks as in the browser however it faces, at every size', () => {
  const catalogue = readCatalogue();
  const baked = lots(catalogue, pavement(), model_smaller_sizes);
  assert.deepEqual(baked[0].plots.length, 1);
  assert(baked[9].plots.length > 10 && baked[9].plots[0].width === catalogue[9].width);
  let turn = 0.1;
  baked.forEach(({ plots }, model) => plots.forEach((plot, i) => {
    const seed = (i + model) % 8, facing = turn = (turn + 2.399) % (2 * Math.PI);
    const { back, ground, roofs, layout } = drawn(model, plot, catalogue, pavement(), seed, facing);
    const { fills, bays } = plot.looks[plot.seeds[seed]];
    const look = lights(facing);
    const left = fills.flatMap(({ colour, front, side, alpha, fall = [0, 0], polygons }) => polygons.map(polygon => {
      const [cos, sin] = [Math.cos(back), Math.sin(back)];
      const move = [fall[0] * cos - fall[1] * sin, fall[0] * sin + fall[1] * cos];
      return { colour: colour ?? front?.[look.front] ?? side[look.side], alpha,
        polygon: polygon.map((v, k) => polygon.length === 3 && k === 2 ? v : v + move[k % 2]) };
    }));
    for (const { colour, alpha, polygons } of [...ground, ...roofs]) {
      for (const polygon of polygons) {
        const at = left.findIndex(piece => piece.colour === colour && piece.alpha === alpha &&
          piece.polygon.length === polygon.length && piece.polygon.every((v, k) => Math.abs(v - polygon[k]) < 0.02));
        assert(at >= 0, `model ${model}, ${plot.width} by ${plot.depth}, facing ${facing}`);
        left.splice(at, 1);
      }
    }
    assert.equal(left.length, 0);
    assert.equal(bays.length, layout.bays.length);
  }));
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

test('a give-way sign is white with a red edge and points the way its traffic goes', () => {
  const [face, edge, ...more] = giveWay();
  const poly = [1, 0, -0.5, 0.866, -0.5, -0.866];
  assert.deepEqual(face, { fill: 0xffffff, alpha: 1, shapes: [{ poly }] });
  assert.deepEqual(edge, { stroke: 0xd83a3a, alpha: 1, width: 0.4, shapes: [{ poly }] });
  assert.deepEqual(more, []);
});
