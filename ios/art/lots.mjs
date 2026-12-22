// Bake every look of every building that the web game draws from above. A
// lot has its entrance at the bottom and its middle at 0, 0, in metres.
import assert from 'node:assert/strict';
import { Graphics } from 'pixi.js';
import { drawBuildings } from '../../app/src/map/buildings.ts';

/** As many looks as the solid buildings of orbit.mjs have, by the same
 *  seeds, so that a home keeps its shape when the player tilts the map. */
export const SEEDS = 8;
/** The light always comes from the north west, so a pitched roof changes
 *  colour with the way the building faces: once for each eighth of a turn,
 *  which is as finely as the web game shades it. */
const TURNS = 8;

const cm = x => Math.round(x * 100) / 100 + 0;

/** Turns x, y pairs, or a disc of x, y and radius, about 0, 0. */
function turned(points, angle) {
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  return points.map((v, i) => i % 2 ? points[i - 1] * sin + v * cos
    : i + 1 < points.length ? v * cos - points[i + 1] * sin : v);
}

const moved = (points, dx, dy) => points.map((v, i) => i % 2 ? v + dy : i + 1 < points.length ? v + dx : v);

/** The web draws a round thing with corners that do not turn with the lot.
 *  Tell the phones its middle and radius instead. */
function simple(polygon) {
  const count = polygon.length / 2;
  if (count < 12) return polygon;
  const [x, y] = [0, 1].map(axis => polygon.reduce((sum, v, i) => sum + (i % 2 === axis ? v : 0), 0) / count);
  const radii = Array.from({ length: count }, (_, i) => Math.hypot(polygon[2 * i] - x, polygon[2 * i + 1] - y));
  assert(radii.every(r => Math.abs(r - radii[0]) < 0.001), 'a disc is round');
  return [x, y, radii[0]];
}

const close = (a, b) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < 0.002);
const same = values => values.every(value => value === values[0]) ? values[0] : values;

/** What the web game draws for a building that faces `turn` eighths of a
 *  turn from the x axis, in the frame of the lot. */
function drawn(model, { width, depth }, catalogue, pavement, seed, turn) {
  const facing = turn * 2 * Math.PI / TURNS, back = Math.PI / 2 - facing;
  const [ground, roofs] = [new Graphics(), new Graphics()];
  const plot = new Float32Array([0, 0, 0, model, width, depth]);
  // Keep the angle in full: a Float32Array would tilt a square roof a hair.
  const site = Object.assign([...plot], { 2: facing });
  const [layout] = drawBuildings(ground, roofs, site, catalogue, pavement, undefined, [seed]);
  const flat = ({ coats }) => coats.map(({ fill, alpha, shapes }) => ({
    colour: fill, alpha, polygons: shapes.map(({ poly }) => turned(simple(poly), back)),
  }));
  return { back, ground: flat(ground), roofs: flat(roofs), layout };
}

function look(model, entry, catalogue, pavement, seed) {
  const turns = Array.from({ length: TURNS }, (_, turn) => drawn(model, entry, catalogue, pavement, seed, turn));
  const [first] = turns;
  for (const { ground } of turns) {
    assert(ground.every(({ colour, polygons }, i) => colour === first.ground[i].colour &&
      polygons.every((polygon, j) => close(polygon, first.ground[i].polygons[j]))), 'the ground turns with the lot');
  }

  // A shadow falls the same way on the map however the building stands.
  // Between two that face away from each other, it lies on either side.
  const isShadow = ({ alpha }) => alpha < 1;
  const shadows = first.roofs.filter(isShadow).flatMap(({ colour, alpha }, coat) => {
    const all = turns.map(({ roofs }) => roofs.filter(isShadow)[coat].polygons);
    return all[0].map((polygon, i) => {
      const opposite = all[TURNS / 2][i];
      const shape = polygon.map((v, k) => (v + opposite[k]) / 2);
      const fall = turned([(polygon[0] - opposite[0]) / 2, (polygon[1] - opposite[1]) / 2], -first.back);
      turns.forEach(({ back }, turn) => {
        const [dx, dy] = turned(fall, back);
        assert(close(all[turn][i], moved(shape, dx, dy)), 'a shadow only moves');
      });
      return { colour, alpha, fall: fall.map(cm), polygon: shape };
    });
  });

  // The rest stays where it is, but may change colour.
  const solid = turns.map(({ roofs }) => roofs.filter(coat => !isShadow(coat))
    .flatMap(({ colour, polygons }) => polygons.map(polygon => ({ colour, polygon }))));
  const pieces = solid[0].map(({ polygon }) => ({
    colour: same(solid.map(pieces => {
      const at = pieces.findIndex(piece => piece.polygon && close(piece.polygon, polygon));
      assert(at >= 0, 'a roof turns with the lot');
      const { colour } = pieces[at];
      // Use each piece once, as two may cover the same ground.
      pieces[at] = {};
      return colour;
    })),
    alpha: 1, polygon,
  }));

  const fills = [];
  const add = ({ colour, alpha, fall }, polygon) => {
    const style = { ...(Array.isArray(colour) ? { colours: colour } : { colour }), alpha, ...(fall && { fall }) };
    const last = fills.at(-1);
    if (last && JSON.stringify({ ...last, polygons: undefined }) === JSON.stringify(style)) last.polygons.push(polygon.map(cm));
    else fills.push({ ...style, polygons: [polygon.map(cm)] });
  };
  for (const coat of first.ground) for (const polygon of coat.polygons) add(coat, polygon);
  for (const piece of [...shadows, ...pieces]) add(piece, piece.polygon);

  const { heading, bays, loading, loadingHeading = heading } = first.layout;
  const place = at => turned(at, first.back).map(cm);
  return {
    fills,
    // Where cars stand, and lorries unload, with the way they point.
    bays: bays.map(place), heading: cm(heading + first.back),
    ...(loading && { loading: place(loading), loadingHeading: cm(loadingHeading + first.back) }),
  };
}

export function lots(catalogue, pavement) {
  return catalogue.map((entry, model) => {
    const looks = [], seeds = [];
    for (let seed = 0; seed < SEEDS; seed++) {
      const key = JSON.stringify(look(model, entry, catalogue, pavement, seed));
      const index = looks.indexOf(key);
      seeds.push(index < 0 ? looks.push(key) - 1 : index);
    }
    return { width: entry.width, depth: entry.depth, seeds, looks: looks.map(key => JSON.parse(key)) };
  });
}
