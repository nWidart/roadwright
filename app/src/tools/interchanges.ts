// Motorway layouts, in the order of interchange::Shape::ALL.
import type { Graphics } from 'pixi.js';
import { svgElement, svgIcon } from '../icons';
import { eachLine } from '../map/draw';
import type { Sim } from '../pkg/sim_wasm.js';
import { MOTORWAY, INK, LEVELS, REFUSED, hex } from '../theme';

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
  {
    // The two ways of the street cross in an X each side of the motorway.
    name: 'Diverging diamond', stat: 'Traffic swaps sides to turn left freely',
    icon: icon(
      'M2 16C8 16 10 10 16 10S24 16 30 16C24 16 22 22 16 22S8 16 2 16Z',
      'M16 1V3C16 5 19.5 5 19.5 6.5L12.5 13.5V18.5L19.5 25.5C19.5 27 16 27 16 29V31' +
        'M16 3C16 5 12.5 5 12.5 6.5L19.5 13.5V18.5L12.5 25.5C12.5 27 16 27 16 29',
    ),
  },
];

export function drawConflicts(layer: Graphics, hits: Float32Array, pixel: number) {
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
