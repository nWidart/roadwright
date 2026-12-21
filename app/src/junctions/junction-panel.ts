// The lanes panel: a drawing of one junction from above with every
// connection through it, lane in to lane out. The player clicks a lane in
// to pick it. Then every lane out shows, with a line to it: a full line
// where the lane is connected to it, a faint dashed one where it is not.
// A click on a line, or on the ring at its end, connects it or cuts it,
// and the lane stays picked to change more. A connection that is cut stays
// on the drawing, faint, to put back with one more click.

import { layouts, layoutUnlocksAt } from '../tools/layouts';
import { binding } from '../settings';
import { button, element } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import { svgElement } from '../icons';
import { Schematic, readJunction, pressable, laneName, entryName, type Lane, type Link } from './schematic';
import type { SoundName } from '../sound';
import { INK, hex } from '../theme';

/** The turns `lane_turning` gives, by number. */
export const TURNS = ['U-turn', 'Left', 'Straight on', 'Right'];

/** The ring at the end of a way out of the lane picked: a tick where they
 *  are connected, a plus where they are not, and a cross over the tick
 *  while the pointer is on it. */
function endRing(view: Schematic, exit: number, color: string, on: boolean): SVGGElement {
  // Drawn 9 px across, then made smaller to fit in the lane.
  const r = 9;
  const size = Math.min(1, view.fits() / r);
  const [x, y] = view.along(exit, 20 * size);
  const mark = svgElement('g', { class: 'ring', transform: `translate(${x} ${y}) scale(${size})` }) as SVGGElement;
  mark.append(
    svgElement('circle', { r, fill: on ? color : '#fff', stroke: on ? hex(INK) : color, 'stroke-width': 2.5 }),
    svgElement('path', {
      ...(on ? { class: 'tick' } : {}),
      d: on ? 'M-4.5 0.5l3 3 6-7' : 'M-4.5 0h9M0 -4.5v9',
      stroke: on ? '#fff' : color,
      'stroke-width': 2.5,
      'stroke-linecap': 'round',
      'stroke-linejoin': 'round',
      fill: 'none',
    }),
  );
  if (on) {
    mark.append(svgElement('path', { class: 'cross', d: 'M-4 -4l8 8M4 -4l-8 8', stroke: '#fff', 'stroke-width': 2.5, 'stroke-linecap': 'round' }));
  }
  return mark;
}

const HOW_PICK = 'Click a dot to pick a lane coming in, and choose where its traffic can go.';
const howChoose = () => `Click a way out to connect it or to cut it. Press ${binding('stepBack')} or click the dot again when done.`;

/** The panel for the lanes of the junction being changed. */
export class JunctionPanel {
  /** The junction the panel shows, or -1. */
  node = -1;
  /** The lane in that is picked, to change where it goes, or -1. */
  private picked = -1;
  private card: HTMLElement;
  private title: HTMLElement;
  private state: HTMLElement;
  private demand = element('p', { className: 'demand' });
  private drawing: HTMLElement;
  /** The lane picked, and how many ways out it has. */
  private pickedName: HTMLElement;
  /** What a click does, or would do on what the pointer is on. It keeps its
   *  height as it changes, or the drawing would move under the pointer. */
  private how: HTMLElement;
  /** What `how` says while the pointer is on nothing. A field, not a local
   *  of `draw`: a way out that had the focus blurs as the drawing is drawn
   *  again without it, and must then say what the new drawing says. */
  private idle = '';
  private resetButton: HTMLButtonElement;
  private improve = element('details');
  /** What the drawing was last drawn from, to draw it again only when it
   *  changes. */
  private drawn = '';

  constructor(
    private sim: Sim,
    private announce: (message: string, sound?: SoundName) => void,
    /** Called when the connections change, so the map can show it. */
    private changed: () => void,
    private preview: (node: number, layout: number | 'slips') => void,
    private slip: number,
  ) {
    this.card = element('aside', { id: 'junction-panel', className: 'card', hidden: true });
    this.card.setAttribute('aria-labelledby', 'junction-name');
    this.title = element('h2', { id: 'junction-name', textContent: 'Junction lanes', tabIndex: -1 });
    this.state = element('p', { className: 'state' });
    this.drawing = element('div', { className: 'drawing' });
    this.pickedName = element('p', { className: 'picked-name' });
    this.how = element('p', { className: 'how' });
    this.how.setAttribute('aria-live', 'polite');
    this.resetButton = button('Back to default', '', () => {
      this.sim.junction_reset(this.node);
      this.announce('Junction back to default');
      this.afterChange();
    });
    const actions = element('p', { className: 'actions' });
    actions.append(this.resetButton);
    this.improve.append(element('summary', { textContent: 'Improve junction' }));
    this.improve.ontoggle = () => {
      if (this.improve.open && this.node >= 0) this.showImprovements();
    };
    this.card.append(
      this.title,
      button('×', 'Close', () => this.open(-1), 'close ui-icon'),
      this.state,
      this.improve,
      this.demand,
      this.drawing,
      this.pickedName,
      this.how,
      actions,
    );
    document.body.append(this.card);
  }

  /** Shows the junction `node`, or puts the panel away with -1. */
  open(node: number) {
    this.improve.open = false;
    this.node = node;
    this.picked = -1;
    this.drawn = '';
    this.refresh();
  }

  private showImprovements() {
    const node = this.node;
    const items = element('div', { className: 'edit-actions' });
    this.improve.replaceChildren(this.improve.firstElementChild!, items);
    const add = (name: string, value: number | 'slips', level: number) => {
      const locked = level > this.sim.city_level();
      const item = button(name + (locked ? ` · Level ${level}` : ''), '', () => this.preview(node, value));
      item.disabled = locked;
      items.append(item);
    };
    if (this.sim.ring_centre(node).length) {
      add('Roundabout slips', 'slips', this.sim.road_type_unlocks_at(this.slip));
      return;
    }
    const arms = new Set(readJunction(this.sim, node).lanes.map(lane => lane.road)).size;
    if (arms < 3 || this.sim.motorway_at(node)) {
      items.replaceWith('Select a street junction with at least three roads.');
      return;
    }
    const turn = layouts.findIndex(l => l.kind === 'turn' && l.shape === (arms === 3 ? 1 : 0));
    add('Add turn lanes', turn, layoutUnlocksAt(this.sim, turn));
    layouts.forEach((layout, i) => {
      if (layout.kind === 'ring') add(layout.name, i, layoutUnlocksAt(this.sim, i));
    });
  }

  /** One step back, as Esc asks: lets go of the lane picked, or with none
   *  puts the panel away. */
  back() {
    if (this.picked >= 0) this.pick(-1);
    else this.open(-1);
  }

  /** Brings the panel up to date. */
  refresh() {
    const { lanes, links } = this.node >= 0 ? readJunction(this.sim, this.node) : { lanes: [], links: [] };
    const alive = lanes.length > 0;
    this.card.hidden = !alive;
    if (!alive) {
      this.node = -1;
      return;
    }
    if (!lanes.some((lane) => lane.coming && lane.lane === this.picked)) this.picked = -1;
    this.demand.textContent = this.sim.junction_demand(this.node, this.picked)
      .replaceAll('←', 'Left').replaceAll('↑', 'Straight').replaceAll('→', 'Right').replaceAll('↩', 'U-turn');
    const standard = this.sim.junction_is_default(this.node);
    const lit = this.sim.has_lights(this.node);
    const blocked = standard ? this.sim.junction_cut_off(this.node) : [];
    this.state.textContent = blocked.length
      ? `No automatic turn at ${Math.round(blocked[2])}°. Pick an incoming lane and click the dashed way out to allow it.`
      : standard
      ? 'Default: lanes joined by the game, the usual rules of the road.'
      : 'Changed by you' + (lit ? ', with traffic lights.' : '.');
    this.resetButton.setAttribute('aria-disabled', String(standard));
    const key = JSON.stringify([lanes, links, this.picked]);
    if (key !== this.drawn) {
      this.drawn = key;
      this.draw(lanes, links);
      if (this.improve.open) this.showImprovements();
    }
  }

  private pick(lane: number) {
    this.picked = lane;
    this.refresh();
  }

  private afterChange() {
    this.changed();
    this.refresh();
  }

  /** Connects lane `entry` to lane `exit`, or cuts them apart if `on`. */
  private toggle(entry: number, exit: number, on: boolean) {
    if (this.sim.junction_connect(entry, exit, !on)) this.announce(on ? 'Way out cut' : 'Way out connected', 'sign');
    else if (!on && this.sim.motorway_at(this.node)) this.announce('Motorway lanes can merge or split without crossing', 'refused');
    else this.announce('Each road keeps at least one way out', 'refused');
    this.afterChange();
  }

  /** The drawing, with every connection through the junction, or with the
   *  ways out of the lane picked. */
  private draw(lanes: Lane[], links: Link[]) {
    // Which dot or way out had the focus, to give it back after.
    const focused = document.activeElement?.closest?.('[data-key]')?.getAttribute('data-key');
    const view = new Schematic(lanes, 380);
    const svg = view.svg;
    svg.setAttribute('aria-label', `${links.length} connections through the junction`);
    const picked = view.lane(this.picked);
    svg.classList.toggle('picking', Boolean(picked));
    // A click on the drawing away from the lanes lets go of the lane.
    svg.addEventListener('click', () => this.pick(-1));
    const entries = lanes.filter((lane) => lane.coming);
    const exits = lanes.filter((lane) => !lane.coming);

    for (const [entry, exit] of links) {
      if (entry === this.picked) continue;
      const shown = view.link(entry, exit, view.color(entry), 4, { class: 'link', 'data-entry': entry }, true);
      pressable(shown, () => this.pick(entry));
    }

    this.idle = picked ? howChoose() : HOW_PICK;
    this.how.textContent = this.idle;
    this.pickedName.textContent = '';
    if (picked) {
      const color = view.color(picked.lane);
      const ways = exits.map((exit) => ({ exit, turn: this.sim.lane_turning(picked.lane, exit.lane), on: links.some(([from, to]) => from === picked.lane && to === exit.lane) }));
      const count = ways.filter((way) => way.on).length;
      this.pickedName.textContent = `${entryName(picked)}: ${count} of ${ways.length} ways out`;
      // Keep the original lane IDs. Tab through ordinary turns before U-turns.
      ways.sort((a, b) => Number(a.turn === 0) - Number(b.turn === 0) || Number(a.on) - Number(b.on));
      for (const { exit, on, turn: index } of ways) {
        const turn = TURNS[index];
        const name = exit.count > 1 ? `${turn}, into ${laneName(exit)}` : turn;
        const way = view.link(
          picked.lane,
          exit.lane,
          color,
          on ? 5 : 3,
          { class: 'way', tabindex: 0, role: 'switch', 'aria-checked': String(on), 'aria-label': name, 'data-key': `exit-${exit.lane}` },
          true,
        );
        way.append(endRing(view, exit.lane, color, on));
        pressable(way, () => this.toggle(picked.lane, exit.lane, on));
        const hint = () => (this.how.textContent = `${name}: ${on ? 'click to cut' : 'click to connect'}.`);
        way.addEventListener('pointerenter', hint);
        way.addEventListener('focus', hint);
        const leave = () => (this.how.textContent = this.idle);
        way.addEventListener('pointerleave', leave);
        way.addEventListener('blur', leave);
      }
    }

    for (const lane of entries) {
      const count = links.filter(([from]) => from === lane.lane).length;
      const color = view.color(lane.lane);
      const isPicked = lane.lane === this.picked;
      // A lane with no way out is drawn as a ring, not a dot.
      const dot = view.dot(lane.lane, count > 0 ? color : '#fff', isPicked ? 10 : 8, {
        class: 'handle',
        tabindex: 0,
        role: 'button',
        'aria-pressed': String(isPicked),
        'aria-label': `${entryName(lane)}: ${count} ways out`,
        'data-key': `dot-${lane.lane}`,
        ...(count === 0 ? { stroke: color, 'stroke-width': 3 } : {}),
      });
      pressable(dot, () => this.pick(isPicked ? -1 : lane.lane));
      // Points out where a lane goes before it is picked.
      dot.addEventListener('pointerenter', () => {
        svg.classList.add('peek');
        for (const shown of svg.querySelectorAll(`.link[data-entry="${lane.lane}"]`)) shown.classList.add('lit');
      });
      dot.addEventListener('pointerleave', () => {
        svg.classList.remove('peek');
        for (const shown of svg.querySelectorAll('.lit')) shown.classList.remove('lit');
      });
    }

    this.drawing.replaceChildren(svg);
    if (focused) svg.querySelector<SVGElement>(`[data-key="${focused}"]`)?.focus();
  }
}
