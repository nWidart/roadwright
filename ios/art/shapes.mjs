// The small things of the flat map, as shapes in metres: what the web game
// draws, written down while it draws. See docs/native-handoff.md for the
// order to draw them in.
import assert from 'node:assert/strict';
import { Graphics } from 'pixi.js';
import { filled } from './pixi.mjs';
import * as theme from '../../app/src/theme.ts';
import { Cars, DETAIL_ZOOM } from '../../app/src/map/cars.ts';
import { KERB, noise } from '../../app/src/map/draw.ts';
import { FAR_KERB, drawMarkings, outlineAlpha } from '../../app/src/map/roads.ts';
import { Trees } from '../../app/src/map/scenery.ts';
import { YIELD, drawControl } from '../../app/src/junctions/signs.ts';
import { LEAST_WIDTH, SHOWN_FROM, passengers, shelter } from '../../app/src/transit/shelters.ts';
import { seats } from '../../app/src/transit/stop-model.ts';

const round = x => Math.round(x * 1000) / 1000 + 0;

/** Every colour and number of the web's theme, by name. */
export const colours = () => Object.fromEntries(
  Object.entries(theme).filter(([, value]) => typeof value !== 'function'));

/** A shape `size` times as big, with `dx`, `dy` as its new origin. */
function moved(shape, dx, dy, size = 1) {
  const place = points => points.map((v, i) => round((v - (i % 2 ? dy : dx)) * size));
  if (shape.box) {
    const [x, y, width, height] = shape.box;
    return { box: [...place([x, y]), round(width * size), round(height * size)], round: round(shape.round * size) };
  }
  if (shape.oval) {
    const [x, y, rx, ry] = shape.oval;
    return { oval: [...place([x, y]), round(rx * size), round(ry * size)] };
  }
  assert(shape.poly);
  return { poly: place(shape.poly) };
}

const movedCoat = ({ shapes, width, ...coat }, dx, dy, size = 1) => ({
  ...coat, ...(width && { width: round(width * size) }), shapes: shapes.map(shape => moved(shape, dx, dy, size)),
});

/** A colour seen through the paint of a car, as Pixi tints a picture. */
const tinted = (colour, paint) => [16, 8, 0].reduce((all, shift) =>
  all | Math.round(((colour >> shift) & 255) * ((paint >> shift) & 255) / 255) << shift, 0);

/** Each class of vehicle, driving along x, with the middle of its front
 *  bumper at 0, 0. */
export function vehicles(length) {
  const cars = new Cars({ generateTexture: ({ target }) => target.children[0] }, length);
  const kinds = cars.models.map(({ length, width, texture, colours }, kind) => ({
    length, width,
    // One look for each paint: a vehicle's paint number modulo their count.
    looks: colours.map((colour, paint) => {
      // From far away the browser draws a plain box in this colour.
      const frame = Float32Array.of(0, 0, 0, 0, 0, 0, paint, 0, kind, 0, 0, 0, 0, 0);
      cars.draw(frame, 1, frame.length, 1, DETAIL_ZOOM / 2);
      return {
        far: cars.layer.children[0].tint,
        coats: filled(texture.coats).map(coat => ({ ...movedCoat(coat, length, width / 2), fill: tinted(coat.fill, colour) })),
      };
    }),
  }));
  return { detailFrom: DETAIL_ZOOM, kinds };
}

/** The crowns, for a radius of 1 m. Each coat goes over every tree before
 *  the next one starts. */
export function trees() {
  const count = 40, apart = 100;
  const spots = Float32Array.from({ length: 3 * count }, (_, i) => [apart * i / 3, 0, 1][i % 3]);
  const layer = new Graphics();
  new Trees(layer, spots, { revision: 0, changes: () => null, taken: () => false }).draw();
  return theme.TREES.map((_, kind) => {
    const at = 3 * Array.from({ length: count }, (_, i) => i).find(i => Math.floor(noise(3 * i) * theme.TREES.length) === kind);
    // A leafy crown is turned by a chance amount: turn it back.
    const turn = kind === 2 ? 0 : -noise(at + 2) * Math.PI;
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const coats = filled(layer.coats).flatMap(({ fill, alpha, shapes }) => {
      const mine = shapes.filter(({ poly, oval }) => Math.abs((poly ?? oval)[0] - spots[at]) < apart / 2)
        .map(shape => moved(shape, spots[at], 0));
      if (!mine.length) return [];
      if (mine[0].oval) return [{ fill, alpha, x: 0, y: 0, shapes: mine }];
      const [{ poly }] = mine;
      const middle = axis => round(poly.filter((_, i) => i % 2 === axis).reduce((a, b) => a + b) * 2 / poly.length);
      const [x, y] = [middle(0), middle(1)];
      const crown = poly.map((v, i) => {
        const [u, w] = i % 2 ? [poly[i - 1] - x, v - y] : [v - x, poly[i + 1] - y];
        return round(i % 2 ? u * sin + w * cos : u * cos - w * sin);
      });
      return [{ fill, alpha, x, y, shapes: [{ poly: crown }] }];
    });
    assert.equal(coats.length, 5, 'shadow, outline, crown, highlight and glints');
    return { coats };
  });
}

/** A bus shelter with its front edge on the kerb at 0, 0, x along the kerb
 *  and the street towards y, and the people who wait at it, first come
 *  first. */
export function shelters() {
  const queue = new Graphics();
  passengers(queue, seats.length);
  const each = queue.coats.length / seats.length;
  const metres = coats => coats.map(coat => movedCoat(coat, 0, 0, 0.1));
  return {
    shownFrom: SHOWN_FROM, leastWidth: LEAST_WIDTH,
    coats: metres(shelter().coats),
    people: seats.map((_, i) => metres(queue.coats.slice(i * each, (i + 1) * each))),
  };
}

/** A give-way sign of size 1 for traffic that goes along x, with its middle
 *  at 0, 0. Its edge is as wide as the web draws it at zoom 4. */
export function giveWay() {
  const layer = new Graphics();
  drawControl(layer, YIELD, 0, 0, 0, 1 / 4);
  const size = layer.coats[0].shapes[0].poly[0];
  return layer.coats.map(coat => movedCoat(coat, 0, 0, 1 / size));
}

/** The surface of a road at each speed limit in km/h, on the ground and
 *  raised, and how each kind of line is painted, in the order to paint them. */
export function roads(speeds, laneWidth) {
  const surfaces = speeds.map(kmh => {
    const colour = theme.roadColour(kmh / 3.6);
    return {
      kmh, colour, ink: theme.roadInk(kmh / 3.6),
      raised: theme.LEVELS.slice(1).map(level => theme.mix(colour, level, theme.LEVEL_TINT)),
    };
  });
  const [dark, light] = [speeds[0], speeds.at(-1)];
  assert.notEqual(theme.roadInk(dark / 3.6), theme.roadInk(light / 3.6));
  const layer = new Graphics();
  drawMarkings(layer, [0, 1, 2, 3, 5, 6, 7, 8].flatMap(kind =>
    [dark, light].flatMap(kmh => [2, kind, kmh / 3.6, 0, 1000 * kind + kmh, 100, 1000 * kind + kmh])), laneWidth);
  const markings = layer.coats.map(({ stroke, width, alpha, cap = 'butt', join = 'miter', shapes }) => {
    const [first, second] = shapes.map(({ line }) => line);
    return {
      kind: Math.floor(first[1] / 1000), light: first[1] % 1000 === light, colour: stroke, alpha, width, cap, join,
      // Drawn, then not drawn, from this far along the line.
      ...(second && { dash: [round(first[2] - first[0]), round(second[0] - first[2])], start: round(first[0]) }),
    };
  });
  assert.equal(markings.length, 16);
  // The wider outline comes in evenly as the camera moves away.
  const slope = (outlineAlpha(0.6) - outlineAlpha(0.5)) / 0.1;
  const zoomAt = alpha => round(0.6 + (alpha - outlineAlpha(0.6)) / slope);
  const farKerb = { width: round(FAR_KERB), none: zoomAt(0), full: zoomAt(1) };
  return { kerb: KERB, farKerb, surfaces, markings };
}
