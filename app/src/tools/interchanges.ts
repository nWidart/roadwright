// Motorway layouts, in the order of interchange::Shape::ALL.
import type { Graphics } from 'pixi.js';
import { svgElement, svgIcon } from '../icons';
import { eachLine, polyline } from '../map/draw';
import { drawArrows } from '../map/roads';
import { surfaceAt } from '../map/decks';
import type { Sim } from '../pkg/sim_wasm.js';
import { MOTORWAY, BUILDABLE, INK, LEVELS, REFUSED, hex, mix } from '../theme';

/** At toolbar size, show the outline of each ramp and a blue bridge. */
function icon(ramps: string, bridge = 'M16 1V31') {
  const stroke = (d: string, width: number, color: number) =>
    svgElement('path', { d, fill: 'none', stroke: hex(color), 'stroke-width': width, 'stroke-linejoin': 'round' });
  const motorway = 'M1 16H31';
  return svgIcon(
    stroke(ramps, 2, INK), stroke(motorway, 4.5, INK), stroke(motorway, 2, MOTORWAY),
    stroke(bridge, 4.5, INK), stroke(bridge, 2, LEVELS[1]),
  );
}

const leaves = 'M16 9A5 5 0 1 0 9 14M16 23A5 5 0 1 0 23 18';
export const interchanges = [
  {
    name: 'Diamond', stat: 'Four ramps to a local road',
    icon: icon('M2 16C8 16 10 6 16 6S24 16 30 16C24 16 22 26 16 26S8 16 2 16Z'),
  },
  {
    name: 'Cloverleaf', stat: 'A loop for every left turn',
    icon: icon(leaves + 'M16 9A5 5 0 1 1 23 14M16 23A5 5 0 1 1 9 18'),
  },
  {
    name: 'Partial cloverleaf', stat: 'Two loops to a local road',
    icon: icon(leaves + 'M2 16Q6 26 16 29M30 16Q26 6 16 3'),
  },
  {
    name: 'Trumpet', stat: 'Three arms and one loop',
    icon: icon('M2 16Q16 17 16 30Q16 17 30 16M14 11A4 4 0 1 0 9 15', 'M16 31V11C16 1 5 1 2 15'),
  },
];

/** Draw the upper deck last so the two roads visibly pass over each other. */
export function drawInterchange(layer: Graphics, sim: Sim, pixel: number) {
  const lines = sim.preview_lines();
  const kinds = sim.preview_line_kinds();
  const levels = sim.preview_heights();
  const hits = sim.interchange_conflicts();
  const blocked = blockedRoads(hits);
  const clear = sim.preview_buildable() ? BUILDABLE : 0x9fc8df;
  for (const raised of [false, true]) {
    const arrows: number[] = [];
    for (const outline of [true, false]) {
      let i = 0;
      eachLine(lines, 0, (from, to, at) => {
        const color = blocked.has(i / 2) ? REFUSED : clear;
        const base = blocked.has(i / 2) ? color : mix(color, 0xffffff, 0.48);
        const height = (levels[i] + levels[i + 1]) / 2;
        const width = kinds[i];
        const oneWay = kinds[i + 1] === 1;
        i += 2;
        if ((height > 0) !== raised) return;
        polyline(layer, lines, from, to);
        const border = Math.max(1.2, 1.8 * pixel);
        layer.stroke({
          width: width + (outline ? border : 0),
          color: outline ? mix(color, INK, 0.7) : surfaceAt(base, height),
          join: 'round', cap: 'round',
        });
        if (!outline && oneWay) arrows.push(...lines.subarray(at, to));
      });
    }
    drawArrows(layer, arrows, INK, 0.75);
  }
  for (let i = 0; i < hits.length; i += 3) {
    const x = hits[i], y = hits[i + 1], r = 3 * pixel;
    layer.circle(x, y, 7 * pixel).fill(REFUSED).stroke({ width: 1.5 * pixel, color: INK });
    layer.moveTo(x - r, y - r).lineTo(x + r, y + r).moveTo(x - r, y + r).lineTo(x + r, y - r);
    layer.stroke({ width: 2 * pixel, color: 0xffffff, cap: 'round' });
  }
}

export function blockedRoads(hits: Float32Array) {
  const blocked = new Set<number>();
  for (let i = 2; i < hits.length; i += 3) blocked.add(hits[i]);
  return blocked;
}

/** Keep the entire footprint visible while the player inspects one end at map zoom. */
export function overview(canvas: HTMLCanvasElement, sim: Sim) {
  const ctx = canvas.getContext('2d')!;
  const lines = sim.preview_lines();
  const hits = sim.interchange_conflicts();
  const blocked = blockedRoads(hits);
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  eachLine(lines, 0, (from, to) => {
    for (let i = from; i < to; i += 2) {
      left = Math.min(left, lines[i]);
      right = Math.max(right, lines[i]);
      top = Math.min(top, lines[i + 1]);
      bottom = Math.max(bottom, lines[i + 1]);
    }
  });
  const scale = (canvas.width - 18) / Math.max(right - left, bottom - top);
  ctx.resetTransform();
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.translate(canvas.width / 2, canvas.height / 2);
  ctx.scale(scale, scale);
  ctx.translate(-(left + right) / 2, -(top + bottom) / 2);
  ctx.lineWidth = 3 / scale;
  ctx.lineCap = 'round';
  let road = 0;
  eachLine(lines, 0, (from, to) => {
    ctx.strokeStyle = hex(blocked.has(road++) ? REFUSED : INK);
    ctx.beginPath();
    for (let i = from; i < to; i += 2) ctx.lineTo(lines[i], lines[i + 1]);
    ctx.stroke();
  });
  ctx.fillStyle = hex(REFUSED);
  for (let i = 0; i < hits.length; i += 3) {
    ctx.beginPath();
    ctx.arc(hits[i], hits[i + 1], 6 / scale, 0, Math.PI * 2);
    ctx.fill();
  }
}
