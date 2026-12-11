// The layouts tool: ready-made pieces of road, put down in one click. Each
// one cuts the roads where it goes and joins them to itself. For now there
// is the roundabout; junctions with turn lanes and highway interchanges
// come next.

import type { Graphics } from 'pixi.js';
import { shapeIcon } from './icons';
import { priced } from './pay';
import type { Sim } from './pkg/sim_wasm.js';
import type { SoundName } from './sound';
import type { Item } from './strip';
import { BUILDABLE, INK, MEETS, REFUSED, STREET, hex, mix } from './theme';

/** Width of the ring a roundabout's preview shows, m. */
const RING_WIDTH = 7;
/** The dot where a road meets the ring of a roundabout, px. */
const MEET_PX = 6;

/** The buttons of the layouts tool, for the options strip, in one row. */
export const LAYOUT_ITEMS: Item[] = [
  {
    value: '0',
    name: 'Roundabout',
    icon: shapeIcon(
      ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 5, stroke: hex(INK) }],
      ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 2.5, stroke: hex(STREET) }],
      ['path', { d: 'M16 1v6M16 25v6M1 16h6M25 16h6', 'stroke-width': 4, stroke: hex(INK), fill: 'none' }],
      ['path', { d: 'M21.5 4.5 25 9.5l-6 .5', 'stroke-width': 2, stroke: hex(INK), fill: 'none' }],
    ),
    stat: 'A one-way ring: roads coming in yield to it',
    key: '1',
  },
];

const HELP = ['Click a junction, a road or open ground to build a roundabout there.'];

export class LayoutTool {
  constructor(
    private sim: Sim,
    private report: (message: string, sound?: SoundName) => void,
  ) {}

  help(layout: string): string {
    return HELP[Number(layout)];
  }

  /** Draws the layout where a click at `x`, `y` on the map would build it.
   *  Returns the chips to show beside the pointer, and whether they say why
   *  it cannot be built. */
  preview(layer: Graphics, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const [centreX, centreY, radius, ok, note, cost, ...meets] = this.sim.roundabout_preview(x, y, reach).split('\t');
    const buildable = ok === '1';
    const color = buildable ? BUILDABLE : REFUSED;
    const [cx, cy, r] = [centreX, centreY, radius].map(Number);
    layer.circle(cx, cy, r);
    layer.stroke({ width: RING_WIDTH + 1.1, color: mix(color, INK, 0.45) });
    layer.circle(cx, cy, r);
    layer.stroke({ width: RING_WIDTH, color: mix(color, 0xffffff, 0.45) });
    // A dot where each road would meet the ring.
    for (let at = 0; at < meets.length; at += 2) {
      layer.circle(Number(meets[at]), Number(meets[at + 1]), MEET_PX * pixel);
      layer.fill({ color: buildable ? MEETS : 0xffffff }).stroke({ width: 2.5 * pixel, color: INK });
    }
    return buildable ? [priced(note.split(' · '), Number(cost)), false] : [[note], true];
  }

  /** Builds the layout where a click at `x`, `y` on the map asks. */
  click(x: number, y: number, reach: number) {
    const built = this.sim.roundabout_build(x, y, reach);
    const said = built ? 'Roundabout built' : this.sim.roundabout_preview(x, y, reach).split('\t')[4];
    this.report(said, built ? 'roadBuilt' : 'refused');
  }
}
