// The layouts tool: ready-made pieces of road, put down in one click. Each
// one cuts the roads where it goes and joins them to itself. For now there
// are roundabouts of three sizes; junctions with turn lanes and highway
// interchanges come next.

import type { Graphics } from 'pixi.js';
import { shapeIcon } from './icons';
import { priced } from './pay';
import type { Sim } from './pkg/sim_wasm.js';
import type { SoundName } from './sound';
import type { Item } from './strip';
import { BUILDABLE, INK, MEETS, REFUSED, STREET, hex, mix } from './theme';

/** The dot where a road meets the ring of a roundabout, px. */
const MEET_PX = 6;

/** A roundabout for its button: a ring of `radius` with roads in from the
 *  four sides, and a dashed line between its lanes if it has two. */
function roundaboutIcon(radius: number, lanes: number) {
  const width = 2.5 * lanes;
  const ring = (attributes: Record<string, string | number>): [string, Record<string, string | number>] => [
    'circle',
    { cx: 16, cy: 16, r: radius, fill: 'none', ...attributes },
  ];
  const shapes = [ring({ 'stroke-width': width + 2.5, stroke: hex(INK) }), ring({ 'stroke-width': width, stroke: hex(STREET) })];
  if (lanes > 1) shapes.push(ring({ 'stroke-width': 0.8, stroke: hex(INK), 'stroke-dasharray': '2 2' }));
  const [near, far] = [16 - radius, 16 + radius];
  shapes.push(['path', { d: `M16 1V${near}M16 ${far}V31M1 16H${near}M${far} 16H31`, 'stroke-width': 4, stroke: hex(INK), fill: 'none' }]);
  return shapeIcon(...shapes);
}

/** The buttons of the layouts tool, for the options strip, in one row. Each
 *  value is the number of a size of roundabout in the simulation. */
export const LAYOUT_ITEMS: Item[] = [
  { value: '0', name: 'Small roundabout', icon: roundaboutIcon(6, 1), stat: 'A tight ring of one lane, for streets', key: '1' },
  { value: '1', name: 'Roundabout', icon: roundaboutIcon(9, 1), stat: 'A ring of one lane: roads coming in yield to it', key: '2' },
  { value: '2', name: 'Two-lane roundabout', icon: roundaboutIcon(10, 2), stat: 'A wide ring of two lanes, for busy roads', key: '3' },
];

export class LayoutTool {
  static readonly HELP = 'Click a junction, a road or open ground to build a roundabout there.';

  constructor(
    private sim: Sim,
    private report: (message: string, sound?: SoundName) => void,
  ) {}

  /** Draws the roundabout of `size`, by the value of its button, where a
   *  click at `x`, `y` on the map would build it. Returns the chips to show
   *  beside the pointer, and whether they say why it cannot be built. */
  preview(layer: Graphics, size: number, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const [centreX, centreY, radius, across, ok, note, cost, ...meets] = this.sim
      .roundabout_preview(x, y, reach, size)
      .split('\t');
    const buildable = ok === '1';
    const color = buildable ? BUILDABLE : REFUSED;
    const [cx, cy, r, width] = [centreX, centreY, radius, across].map(Number);
    layer.circle(cx, cy, r);
    layer.stroke({ width: width + 1.1, color: mix(color, INK, 0.45) });
    layer.circle(cx, cy, r);
    layer.stroke({ width, color: mix(color, 0xffffff, 0.45) });
    // A dot where each road would meet the ring.
    for (let at = 0; at < meets.length; at += 2) {
      layer.circle(Number(meets[at]), Number(meets[at + 1]), MEET_PX * pixel);
      layer.fill({ color: buildable ? MEETS : 0xffffff }).stroke({ width: 2.5 * pixel, color: INK });
    }
    return buildable ? [priced(note.split(' · '), Number(cost)), false] : [[note], true];
  }

  /** Builds the roundabout of `size`, by the value of its button, where a
   *  click at `x`, `y` on the map asks. */
  click(size: number, x: number, y: number, reach: number) {
    const built = this.sim.roundabout_build(x, y, reach, size);
    const said = built ? 'Roundabout built' : this.sim.roundabout_preview(x, y, reach, size).split('\t')[5];
    this.report(said, built ? 'roadBuilt' : 'refused');
  }
}
