// A stand-in for the parts of Pixi that the flat map uses. Graphics writes
// down each coat of paint: { fill | stroke, alpha, shapes }. A shape is one
// of { box: [x, y, width, height], round }, { oval: [x, y, rx, ry] },
// { poly: [x, y...] } and { line: [x, y...] }.

import assert from 'node:assert/strict';

/** What a style may say. The exporter would lose anything else. */
const STYLES = { fill: ['color', 'alpha'], stroke: ['color', 'alpha', 'width', 'join', 'cap'] };

function paint(kind, style) {
  const all = typeof style === 'number' ? { color: style, alpha: 1 } : { alpha: 1, ...style };
  for (const name of Object.keys(all)) assert(STYLES[kind].includes(name), `cannot bake a ${kind} with ${name}`);
  assert.equal(typeof all.color, 'number', `a ${kind} needs a colour`);
  assert(kind === 'fill' || all.width > 0, 'a stroke needs a width');
  return all;
}

/** Coats that the phones can only fill. */
export function filled(coats) {
  for (const { fill } of coats) assert(fill !== undefined, 'cannot bake a stroke here');
  return coats;
}

export class Container {
  children = [];
  position = { set() {} };
  scale = { x: 1, y: 1, set() {} };
  tileScale = { x: 1, set(x) { this.x = x; } };
  anchor = { set() {} };
  alpha = 1;
  constructor(options) { Object.assign(this, options); }
  addChild(...children) {
    for (const child of children) child.parent = this;
    this.children.push(...children);
    return children[0];
  }
  setSize(width, height) { Object.assign(this, { width, height }); }
  getLocalBounds() { return { width: 1, height: 1 }; }
  destroy() {}
}

export class Graphics extends Container {
  coats = [];
  #shapes = [];
  #last = [];

  clear() { this.coats = []; this.#shapes = []; return this; }
  #add(shape) { this.#shapes.push(shape); return this; }
  rect(x, y, width, height) { return this.roundRect(x, y, width, height, 0); }
  roundRect(x, y, width, height, round) { return this.#add({ box: [x, y, width, height], round }); }
  circle(x, y, radius) { return this.ellipse(x, y, radius, radius); }
  ellipse(x, y, rx, ry) { return this.#add({ oval: [x, y, rx, ry] }); }
  poly(points) { return this.#add({ poly: Array.from(points) }); }
  moveTo(x, y) { return this.#add({ line: [x, y] }); }
  lineTo(x, y) { this.#shapes.at(-1).line.push(x, y); return this; }
  // As in Pixi, a stroke straight after a fill goes round the same shapes.
  #coat(kind, { color, ...style }) {
    if (this.#shapes.length) this.#last = this.#shapes;
    this.#shapes = [];
    this.coats.push({ [kind]: color, ...style, shapes: this.#last });
    return this;
  }
  fill(style) { return this.#coat('fill', paint('fill', style)); }
  stroke(style) { return this.#coat('stroke', paint('stroke', style)); }
}

export class TilingSprite extends Container {}
export class Sprite extends Container {}
export class Mesh extends Container {}

/** Keeps what it is made with. */
class Plain {
  constructor(...made) { this.made = made; }
}
export class Geometry extends Plain {}
export class Shader extends Plain {}
export class State extends Plain {}
export class Buffer extends Plain {}
export class Rectangle extends Plain {}
export class Polygon extends Plain {}
export class Point extends Plain {}
export const GlProgram = { from: source => source };
export const BufferUsage = {};
export const Texture = { WHITE: {}, from: canvas => ({ canvas, source: {} }) };
