// Turn a fragment shader of the web map into a JavaScript function, so that
// the phones' ground is baked from the very code the browser runs. It knows
// the part of GLSL that those shaders use and stops at anything else.
//
// Every vector is split into plain numbers, which keeps the result fast
// enough to bake whole pictures in Node.
import assert from 'node:assert/strict';

const SIZE = { float: 1, bool: 1, vec2: 2, vec3: 3, vec4: 4 };
const AXES = { x: 0, y: 1, z: 2, w: 3, r: 0, g: 1, b: 2, a: 3 };
const BUILT_IN = {
  abs: x => `Math.abs(${x})`,
  floor: x => `Math.floor(${x})`,
  sin: x => `Math.sin(${x})`,
  fract: x => `fract(${x})`,
  min: (x, y) => `Math.min(${x}, ${y})`,
  max: (x, y) => `Math.max(${x}, ${y})`,
  mod: (x, y) => `(${x} - ${y} * Math.floor(${x} / ${y}))`,
  step: (edge, x) => `(${x} < ${edge} ? 0 : 1)`,
  mix: (x, y, t) => `(${x} + (${y} - ${x}) * ${t})`,
  smoothstep: (from, to, x) => `smoothstep(${from}, ${to}, ${x})`,
};
const LEVELS = [['||'], ['&&'], ['==', '!='], ['<', '>', '<=', '>='], ['+', '-'], ['*', '/']];

const HELPERS = `
  const fract = x => x - Math.floor(x);
  const smoothstep = (from, to, x) => {
    const t = Math.max(0, Math.min(1, (x - from) / (to - from)));
    return t * t * (3 - 2 * t);
  };`;

/** Reads the source into functions, each a list of statements. */
function parse(source) {
  const plain = source
    .replace(/\/\/.*/g, '')
    // Only the flat map is baked, never a raised deck.
    .replace(/#ifdef DECK\s([^#]*)#endif/g, '');
  assert(!plain.includes('#'), 'shader: cannot bake this use of #');
  const words = plain.match(/\d*\.\d+|\d+\.?|\w+|[-+*/<>=!]=|&&|\|\||\S/g);
  let at = 0;
  const peek = (word, ahead = 0) => words[at + ahead] === word;
  const take = word => {
    if (word !== undefined) assert.equal(words[at], word, `shader: near ${words.slice(at - 5, at + 5).join(' ')}`);
    return words[at++];
  };

  function primary() {
    let node;
    if (peek('(')) {
      take();
      node = expression();
      take(')');
    } else if (peek('-')) {
      take();
      return { op: '-', left: { number: 0 }, right: primary() };
    } else if (peek('!')) {
      take();
      return { op: '===', left: { name: 'false' }, right: primary() };
    } else if (/^[\d.]/.test(words[at])) node = { number: Number(take()) };
    else {
      const name = take();
      node = { name };
      if (peek('(')) {
        take();
        const args = [];
        while (!peek(')')) {
          args.push(expression());
          if (!peek(')')) take(',');
        }
        take(')');
        node = { call: name, args };
      }
    }
    while (peek('.')) {
      take();
      node = { pick: take(), of: node };
    }
    return node;
  }
  function binary(level) {
    if (level === LEVELS.length) return primary();
    let left = binary(level + 1);
    while (LEVELS[level].includes(words[at])) left = { op: take(), left, right: binary(level + 1) };
    return left;
  }
  function expression() {
    const test = binary(0);
    if (!peek('?')) return test;
    take();
    const yes = expression();
    take(':');
    return { test, yes, no: expression() };
  }
  function block() {
    if (!peek('{')) return [statement()].flat();
    take();
    const body = [];
    while (!peek('}')) body.push(...[statement()].flat());
    take();
    return body;
  }
  function statement() {
    if (peek('if')) {
      take();
      take('(');
      const test = expression();
      take(')');
      const yes = block();
      let no = [];
      if (peek('else')) { take(); no = block(); }
      return { when: test, yes, no };
    }
    if (peek('discard')) { take(); take(';'); return { discard: true }; }
    if (peek('return')) {
      take();
      const value = expression();
      take(';');
      return { value };
    }
    if (SIZE[words[at]]) {
      const type = take(), all = [];
      do {
        if (all.length) take(',');
        const declare = take();
        take('=');
        all.push({ declare, type, value: expression() });
      } while (peek(','));
      take(';');
      return all;
    }
    const target = take(), op = take(), value = expression();
    take(';');
    assert(['=', '+=', '-=', '*=', '/='].includes(op), `shader: ${target} ${op}`);
    return { target, value: op === '=' ? value : { op: op[0], left: { name: target }, right: value } };
  }

  const functions = {};
  while (at < words.length) {
    if (['precision', 'in', 'uniform'].includes(words[at])) {
      while (take() !== ';');
      continue;
    }
    take();
    const name = take(), params = [];
    take('(');
    while (!peek(')')) {
      params.push({ type: take(), name: take() });
      if (peek(',')) take();
    }
    take(')');
    functions[name] = { params, body: block() };
  }
  return functions;
}

/** Every value in a statement tree. */
function* values(node) {
  if (!node || typeof node !== 'object') return;
  if (!Array.isArray(node)) yield node;
  for (const child of Object.values(node)) yield* values(child);
}

/** Where `name` fades in with the zoom, in pixels per metre: the numbers
 *  of the smoothstep in the first line that sets it from the zoom. */
export function fade(source, name) {
  for (const node of values(parse(source))) {
    if ((node.declare ?? node.target) !== name) continue;
    for (const { call, args } of values(node.value)) {
      if (call === 'smoothstep' && args[2].name === 'zoom') return [args[0].number, args[1].number];
    }
  }
  assert.fail(`shader: ${name} does not fade with the zoom`);
}

/** Compiles a fragment shader to a function of a place on the ground that
 *  gives red, green, blue and alpha from 0 to 1, colour multiplied by alpha,
 *  or null where the shader paints nothing.
 *
 *  `inputs` gives the other inputs as lists of numbers, or of names from
 *  `more`, which the function then takes as arguments. `set` replaces the
 *  value a variable in main starts with, to bake one layer at a time. With
 *  `tile`, in metres, the picture repeats after that distance: each layer of
 *  noise is stretched a little so that a whole number of its cells fits,
 *  and cells past the edge are those from the other side. */
export function compile(source, { inputs, set = {}, tile = 0 }, more = []) {
  const functions = parse(source);
  const lines = [];
  const used = new Set();
  let names = 0, sites = 0;
  /** The layer of noise whose cells are being looked up. */
  let lattice = -1;
  const temp = value => {
    if (/^-?[\w.]+$/.test(value)) return value;
    lines.push(`const t${names} = ${value};`);
    return `t${names++}`;
  };
  const spread = (value, size) => {
    if (value.length === size) return value;
    assert.equal(value.length, 1, 'shader: two sizes that do not go together');
    return Array(size).fill(value[0]);
  };

  function inline(name, args) {
    const { params, body } = functions[name];
    const scope = new Map(params.map((param, i) => [param.name, args[i]]));
    assert(params.every(({ type }, i) => SIZE[type] === args[i].length), `shader: ${name}`);
    // The values may be changed inside, so give them names of their own.
    for (const [key, value] of scope) scope.set(key, variable(value));
    const result = run(body, scope);
    assert(result, `shader: ${name} gives nothing back`);
    return result;
  }
  function variable(value) {
    return value.map(part => {
      lines.push(`let v${names} = ${part};`);
      return `v${names++}`;
    });
  }

  function call(name, args) {
    if (name === 'mat2') return Object.assign(args.flat(), { matrix: true });
    if (SIZE[name]) {
      const parts = args.flat();
      if (parts.length === 1) return spread(parts, SIZE[name]);
      assert(parts.length >= SIZE[name], `shader: ${name} of too few parts`);
      return parts.slice(0, SIZE[name]);
    }
    if (functions[name]) {
      if (!tile || (name !== 'mottling' && name !== 'hash')) return inline(name, args);
      const outer = lattice;
      const [x, y] = args[0];
      let place = args[0];
      if (outer < 0) {
        lattice = sites++;
        place = [temp(`fitX(${lattice}, ${x}, wx, wy)`), temp(`fitY(${lattice}, ${y}, wx, wy)`)];
        lines.push(`if (probe) probe(${lattice}, ${place});`);
      }
      if (name === 'hash') place = [temp(`wrapX(${lattice}, ${place})`), temp(`wrapY(${lattice}, ${place})`)];
      const result = inline(name, [place]);
      lattice = outer;
      return result;
    }
    if (name === 'dot') return [temp(args[0].map((x, i) => `${x} * ${args[1][i]}`).join(' + '))];
    if (name === 'length') return [temp(`Math.hypot(${args[0]})`)];
    assert(BUILT_IN[name], `shader: no function ${name}`);
    const size = Math.max(...args.map(arg => arg.length));
    const all = args.map(arg => spread(arg, size));
    return Array.from({ length: size }, (_, i) => temp(BUILT_IN[name](...all.map(arg => arg[i]))));
  }

  function value(node, scope) {
    if (node.number !== undefined) return [String(node.number)];
    if (node.name) {
      assert(scope.has(node.name), `shader: no variable ${node.name}`);
      return scope.get(node.name);
    }
    if (node.pick) {
      const whole = value(node.of, scope);
      return [...node.pick].map(axis => {
        const part = whole[AXES[axis]];
        assert(part !== undefined, `shader: no part ${axis} here`);
        return part;
      });
    }
    if (node.call) return call(node.call, node.args.map(arg => value(arg, scope)));
    if (node.test) {
      const [test, yes, no] = [node.test, node.yes, node.no].map(part => value(part, scope));
      return yes.map((part, i) => temp(`${test[0]} ? ${part} : ${no[i]}`));
    }
    const left = value(node.left, scope), right = value(node.right, scope);
    assert(!right.matrix, 'shader: a matrix goes on the left');
    if (left.matrix) {
      assert(node.op === '*' && left.length === 4 && right.length === 2, 'shader: only mat2 times vec2');
      return [0, 1].map(row => temp(`${left[row]} * ${right[0]} + ${left[row + 2]} * ${right[1]}`));
    }
    const size = Math.max(left.length, right.length);
    const [a, b] = [spread(left, size), spread(right, size)];
    return a.map((part, i) => temp(`${part} ${node.op} (${b[i]})`));
  }

  /** Writes out the statements. Gives what they return, which only the last
   *  one of a function may do: this makes one long function of them all. */
  function run(body, scope, main = false) {
    const branch = part => {
      assert.equal(run(part, new Map(scope), main), undefined, 'shader: cannot return inside an if');
    };
    for (const [i, node] of body.entries()) {
      if (node.discard) lines.push('return null;');
      else if (node.when) {
        lines.push(`if (${value(node.when, scope)[0]}) {`);
        branch(node.yes);
        lines.push('} else {');
        branch(node.no);
        lines.push('}');
      } else if (node.declare) {
        const fixed = main && node.declare in set;
        if (fixed) used.add(node.declare);
        const start = fixed ? [String(set[node.declare])] : value(node.value, scope);
        scope.set(node.declare, variable(spread(start, SIZE[node.type])));
      } else if (node.target) {
        // Work out every part before changing any of them.
        const parts = value(node.value, scope).map(part => temp(`+${part}`));
        const target = scope.get(node.target);
        spread(parts, target.length).forEach((part, i) => lines.push(`${target[i]} = ${part};`));
      } else {
        assert.equal(i, body.length - 1, 'shader: a return is not the last statement');
        return value(node.value, scope);
      }
    }
  }

  const scope = new Map([['false', ['false']], ['world', ['wx', 'wy']], ['gl_FragColor', variable(Array(4).fill('0'))]]);
  for (const [name, parts] of Object.entries(inputs)) scope.set(name, variable(parts.map(String)));
  run(functions.main.body, scope, true);
  for (const name of Object.keys(set)) assert(used.has(name), `shader: no variable ${name} to set`);
  lines.push(`return [${scope.get('gl_FragColor')}];`);

  // For each layer of noise: how much to stretch it, and how far apart, in
  // cells, a place and its repeats to the right and below are.
  const stretch = Array.from({ length: sites }, () => [0, 0, 0, 0]);
  const repeat = Array.from({ length: sites }, () => [0, 0, 0, 0]);
  const fitX = (site, x, wx, wy) => x + stretch[site][0] * wx + stretch[site][2] * wy;
  const fitY = (site, y, wx, wy) => y + stretch[site][1] * wx + stretch[site][3] * wy;
  // Whole numbers of repeats to take off, worked out without rounding.
  const wrap = (site, x, y, axis) => {
    const [a, b, c, d] = repeat[site];
    const area = a * d - b * c;
    if (!area) return [x, y][axis];
    const right = Math.floor((x * d - y * c) / area), below = Math.floor((y * a - x * b) / area);
    return [x, y][axis] - right * repeat[site][axis] - below * repeat[site][axis + 2];
  };
  const wrapX = (site, x, y) => wrap(site, x, y, 0), wrapY = (site, x, y) => wrap(site, x, y, 1);
  const helpers = { fitX, fitY, wrapX, wrapY };
  const shade = new Function(...Object.keys(helpers), `${HELPERS}
    return (${['wx', 'wy', 'probe', ...more]}) => { ${lines.join('\n')} };`)(...Object.values(helpers));

  // In order, as a layer may shift a later one.
  for (let site = 0; site < sites; site++) {
    const near = 0.0137;
    const places = [[near, near], [near + tile, near], [near, near + tile]].map(([x, y]) => {
      let found;
      shade(x, y, (at, u, v) => { if (at === site) found = [u, v]; });
      return found;
    });
    if (!places[0]) continue;
    const across = places.slice(1).flatMap(([u, v]) => [u - places[0][0], v - places[0][1]]);
    repeat[site] = across.map(Math.round);
    stretch[site] = across.map((cells, i) => (repeat[site][i] - cells) / tile);
    const [a, b, c, d] = repeat[site];
    assert(Math.abs(a * d - b * c) >= 4, 'a tile holds several cells of every layer of noise');
  }
  return shade;
}
