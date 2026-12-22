// Bake the ground of the flat map as square pictures that repeat without a
// seam. The browser shades the ground anew for each frame and lets finer
// detail in as the camera nears. A phone lays the same detail as layers:
//
//   1. fill with `colour`, where there is one;
//   2. repeat each layer's picture over the ground, `metres` to a side, with
//      a corner on the middle of the map, at an alpha of
//      low + (1 - low) * smoothstep(from, to, zoom) for fade [from, to].
//
// `zoom` is in points per metre, as in the browser. The phones go no nearer
// than 8, so every layer is baked as the browser shows it there. A layer that
// is not at its full strength by then is baked where it is: `fade` does the
// rest.
import assert from 'node:assert/strict';
import { asphaltShader } from '../../app/src/map/asphalt.ts';
import { fragment as fieldShader } from '../../app/src/map/fields.ts';
import { fragment as grassShader, meadow } from '../../app/src/map/grass.ts';
import { fragment as waterShader } from '../../app/src/map/water.ts';
import { png } from './png.mjs';
import { compile, fade } from './shader.mjs';

export const CLOSEST = 8;

const byte = x => Math.max(0, Math.min(255, Math.round(255 * x)));
const packed = ([r, g, b]) => (byte(r) << 16) | (byte(g) << 8) | byte(b);

/** The faintest paint that turns `base` into `wanted`. */
export function overlay(base, wanted) {
  const change = wanted.map((x, i) => x - base[i]);
  const alpha = Math.max(...change.map((d, i) => d > 0 ? d / (1 - base[i]) : -d / base[i]));
  // Round the alpha up: the colour then makes up the difference.
  const seen = Math.ceil(alpha * 255 - 1e-6) / 255;
  return seen > 0 ? [...change.map((d, i) => base[i] + d / seen), seen] : [0, 0, 0, 0];
}

/** A square picture from the colour, not multiplied by alpha, of each pixel. */
function picture(side, colourAt) {
  const rgba = new Uint8Array(4 * side * side);
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const colour = colourAt(x, y);
      const alpha = byte(colour[3]);
      // Faint paint needs few shades to look the same, and a picture with
      // few shades is small.
      rgba.set([...colour.slice(0, 3).map(part => alpha && byte(Math.round(part * alpha) / alpha)), alpha],
        4 * (y * side + x));
    }
  }
  return { side, rgba };
}

/** One layer over the plain ground: what the shader adds when only the
 *  variables that `set` leaves alone do anything. A `ground` layer covers
 *  what is under it, and keeps some of its strength when the camera is far
 *  away. The others only touch up the ground. */
function layer(name, shader, plain, { metres, side, set, ground, fades, inputs = {} }) {
  const fading = fade(shader, fades);
  const shaded = (zoom, options) => compile(shader, { inputs: { ...inputs, zoom: [zoom] }, ...options });
  const shade = shaded(Math.max(CLOSEST, fading[1]), { set, tile: metres });
  const data = picture(side, (x, y) => {
    const at = i => (i + 0.5) * metres / side;
    const [r, g, b, a] = shade(at(x), at(y));
    if (ground) return [r, g, b, 1];
    if (plain) return overlay(plain, [r, g, b]);
    return a ? [r / a, g / a, b / a, a] : [0, 0, 0, 0];
  });
  let low = 0;
  if (ground) {
    const [far, near] = [0, CLOSEST].map(zoom => shaded(zoom, { set: { ...set, ...ground } }));
    let both = 0, whole = 0;
    for (let i = 0; i < 400; i++) {
      const [x, y] = [37 * (i % 20), 41 * Math.floor(i / 20)];
      const strength = near(x, y)[1] - plain[1];
      both += (far(x, y)[1] - plain[1]) * strength;
      whole += strength ** 2;
    }
    low = Math.round(both / whole * 100) / 100;
  }
  return { data, layer: { file: name + '.png', metres, low, fade: fading } };
}

/** The colour of a shader with every layer of detail switched off. */
const plainOf = (shader, set, inputs = {}) =>
  compile(shader, { inputs: { ...inputs, zoom: [CLOSEST] }, set })(0, 0).slice(0, 3);

export const LAKE = { flow: ['wx', 'wy', 0, 0], uTime: [0] };

function grass() {
  const off = { mid: 0, fine: 0, grain: 0 };
  const flat = { broad: 0.5, dry: 0 };
  const plain = plainOf(grassShader, { ...off, ...flat });
  return { plain, layers: [
    layer('grass', grassShader, plain, {
      metres: 1600, side: 400, set: off, ground: { dry: 0 }, fades: 'colour',
    }),
    layer('grass-near', grassShader, plain, {
      metres: 150, side: 300, set: { ...flat, fine: 0, grain: 0 }, fades: 'mid',
    }),
    layer('grass-close', grassShader, plain, {
      metres: 40, side: 240, set: { ...flat, mid: 0, grain: 0 }, fades: 'fine',
    }),
  ] };
}

function fields() {
  const inputs = { edge: [-10] };
  const flat = { broad: 0.5, clumps: 0 };
  const plain = plainOf(fieldShader, { ...flat, close: 0 }, inputs);
  return { plain, layers: [
    layer('field', fieldShader, plain, {
      metres: 222, side: 444, set: { close: 0 }, ground: { clumps: 0 }, fades: 'broad', inputs,
    }),
    // A whole number of the squares that may each hold a flower.
    layer('field-close', fieldShader, plain, { metres: 40, side: 400, set: flat, fades: 'close', inputs }),
  ] };
}

function water() {
  // The middle of a channel. Crossings of the ripples sway along a wave,
  // so a whole number of waves has to fit.
  const flat = { bank: 0, deep: 0.5 };
  const plain = plainOf(waterShader, { ...flat, detail: 0 }, LAKE);
  const metres = 2 * Math.PI * 8 / 0.82;
  return { plain, layers: [
    layer('water', waterShader, plain, {
      metres: 128, side: 128, set: { bank: 0, detail: 0 }, fades: 'deep', inputs: LAKE,
    }),
    layer('water-close', waterShader, plain, { metres, side: 368, set: flat, fades: 'detail', inputs: LAKE }),
  ] };
}

/** Stones and stains. The wheel tracks, gutters and drains follow each road
 *  and cannot be a tile. A strip with no width has none of them. */
function asphalt() {
  const shader = `${asphaltShader}
    void main() { gl_FragColor = asphalt(world, vec3(0.), vec3(1.), zoom); }`;
  const { data, layer: made } = layer('asphalt', shader, null, {
    metres: 40, side: 520, set: {}, fades: 'fade',
  });
  return { plain: null, layers: [{ data, layer: made }] };
}

/** Takes the calls that the web game makes on a canvas, and paints. */
class Pen {
  fillStyle = '';
  #at = [0, 0, 1];
  #saved = [];
  #points = [];

  constructor(side) {
    this.side = side;
    /** Colour multiplied by alpha, then alpha, from 0 to 1. */
    this.pixels = new Float64Array(4 * side * side);
  }

  save() { this.#saved.push([...this.#at]); }
  restore() { this.#at = this.#saved.pop(); }
  translate(x, y) { this.#at = [this.#at[0] + x * this.#at[2], this.#at[1] + y * this.#at[2], this.#at[2]]; }
  scale(x, y) { assert.equal(x, y); this.#at[2] *= x; }
  beginPath() { this.#points = []; }
  moveTo(x, y) { assert(!this.#points.length); this.lineTo(x, y); }
  lineTo(x, y) {
    const [left, top, size] = this.#at;
    this.#points.push([left + x * size, top + y * size]);
  }
  arc(x, y, radius) { this.ellipse(x, y, radius, radius, 0); }
  ellipse(x, y, rx, ry, turn) {
    for (let i = 0; i < 24; i++) {
      const [u, v] = [rx * Math.cos(i * Math.PI / 12), ry * Math.sin(i * Math.PI / 12)];
      this.lineTo(x + u * Math.cos(turn) - v * Math.sin(turn), y + u * Math.sin(turn) + v * Math.cos(turn));
    }
  }

  fill() {
    const { side, pixels } = this;
    const [r, g, b, a = 1] = this.fillStyle.match(/[\da-f]{2}/g).map(x => parseInt(x, 16) / 255);
    const ys = this.#points.map(([, y]) => y);
    for (let row = Math.max(0, Math.floor(Math.min(...ys))); row < Math.min(side, Math.max(...ys)); row++) {
      const covered = new Map();
      for (let line = 0; line < 4; line++) {
        const y = row + (line + 0.5) / 4;
        const cuts = this.#points.flatMap(([x0, y0], i) => {
          const [x1, y1] = this.#points[(i + 1) % this.#points.length];
          return (y0 > y) === (y1 > y) ? [] : [x0 + (x1 - x0) * (y - y0) / (y1 - y0)];
        }).sort((p, q) => p - q);
        for (let i = 0; i < cuts.length; i += 2) {
          const [from, to] = [Math.max(0, cuts[i]), Math.min(side, cuts[i + 1])];
          for (let x = Math.floor(from); x < to; x++) {
            covered.set(x, (covered.get(x) ?? 0) + (Math.min(to, x + 1) - Math.max(from, x)) / 4);
          }
        }
      }
      for (const [x, share] of covered) {
        const at = 4 * (row * side + x), alpha = a * share;
        [r, g, b, 1].forEach((part, i) => { pixels[at + i] = part * alpha + pixels[at + i] * (1 - alpha); });
      }
    }
  }
}

/** The tufts and flowers that the web game paints once and repeats. */
function marks() {
  let pen;
  globalThis.document = {
    createElement: () => ({ getContext() { return pen = new Pen(this.width); } }),
  };
  const { children } = meadow(true);
  delete globalThis.document;
  const { alpha, tileScale } = children.at(-1);
  const metres = pen.side * tileScale.x;
  const reduced = by => picture(pen.side / by, (x, y) => {
    const sum = [0, 0, 0, 0];
    for (let v = 0; v < by; v++) {
      for (let u = 0; u < by; u++) {
        for (let i = 0; i < 4; i++) sum[i] += pen.pixels[4 * ((y * by + v) * pen.side + x * by + u) + i];
      }
    }
    const [r, g, b, a] = sum;
    return a ? [r / a, g / a, b / a, a / by ** 2 * alpha] : sum;
  });
  return [
    { data: reduced(1), layer: { file: 'meadow.png', far: 'meadow-far.png', metres, low: 1, fade: [0, 1] } },
    { data: reduced(4), layer: { file: 'meadow-far.png' } },
  ];
}

/** Every kind of ground, and the pixels of the pictures by file name. */
export function pictures() {
  const files = {}, kinds = {};
  for (const [name, bake] of Object.entries({ grass, field: fields, water, asphalt })) {
    const { plain, layers } = bake();
    for (const { data, layer: { file } } of layers) files[file] = data;
    kinds[name] = { colour: plain && packed(plain), layers: layers.map(({ layer }) => layer) };
  }
  const [near, far] = marks();
  files[near.layer.file] = near.data;
  files[far.layer.file] = far.data;
  // Over the shading of the grass, as in the browser.
  kinds.grass.layers.push(near.layer);
  return { kinds, files };
}

/** Every kind of ground, and the pictures as files by name. */
export function ground() {
  const { kinds, files } = pictures();
  return { kinds, files: Object.fromEntries(
    Object.entries(files).map(([name, { side, rgba }]) => [name, png(side, side, rgba)])) };
}
