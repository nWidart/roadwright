// The town's numbers in the overview. Each has its line since the town was
// opened, and is a button for the map layer that shows where it comes from.

import { html, nothing, render } from 'lit-html';
import { find } from '../dom';
import { plot, TownHistory } from './history';
import { chartFor, type Metric } from './charts';
import { setupStatistics } from './statistics';
import { steps_per_day, type Sim } from '../pkg/sim_wasm.js';

interface Vital {
  title: string;
  value: string;
  /** What the number means, or what changed it. */
  note?: string;
  /** The map layer behind the number. */
  layer: string;
  key?: Metric['key'];
}

const layers = html`<svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
  <path d="m12 3 9 5-9 5-9-5z"/><path d="m3 12 9 5 9-5M3 16l9 5 9-5"/>
</svg>`;

export class Vitals {
  readonly statistics: HTMLDialogElement;
  private list = find('#town');
  private record: TownHistory;
  private lines: Partial<Record<Metric['key'], SVGElement>> = {};
  private shown = '';

  constructor(private sim: Sim, private choose: (layer: string) => void, showMap: () => void) {
    this.record = new TownHistory(sim, steps_per_day());
    this.statistics = setupStatistics(this.record, showMap);
  }

  /** Called once after each simulation step. */
  step() {
    if (!this.record.step()) return;
    this.lines = {};
    this.shown = '';
  }

  /** Shows `said`, the parts of the town's status, with the readings the
   *  status has not. `overlay` is the layer on the map now. */
  show(said: string[], overlay: string, open: boolean) {
    const [, , , commute, drive, happy] = this.sim.glance();
    const about = (words: string) => said.find(part => part.includes(words));
    // Counting the queues takes a look at every vehicle.
    const queued = open ? this.sim.queued_vehicles() : 0;
    const vitals: Vital[] = [
      { title: 'Happiness', key: 'happiness', layer: 'mood',
        value: happy < 0 ? 'No residents' : `${Math.round(happy * 100)}%`, note: about('moved out') },
      { title: 'Average trip', key: 'trips', layer: 'traffic',
        value: drive < 0 ? 'No completed trips' : `${Math.round(drive)} s`,
        note: commute < 0 ? undefined : `${commute.toFixed(1)}× empty-road time` },
      { title: 'On the road', key: 'vehicles', layer: 'usage',
        value: `${this.sim.vehicle_count()} cars`, note: queued ? `${queued} in queues` : undefined },
      { title: 'Jobs filled', layer: 'access',
        value: about('jobs filled')!.replace(' jobs filled', ''), note: about('changed job') },
    ];
    const text = JSON.stringify([vitals, overlay, open]);
    if (text === this.shown) return;
    this.shown = text;
    render(vitals.map(({ title, value, note, layer, key }) => {
      const on = overlay === layer;
      return html`<li><button type="button" aria-pressed=${on} title=${on ? 'Hide on the map' : 'Show on the map'}
        @click=${() => this.choose(on ? 'none' : layer)}>
        <span>${title}${note ? html`<small>${note}</small>` : nothing}</span>
        ${key && open ? this.line(key) : nothing}
        <strong>${value}</strong>
        ${layers}
      </button></li>`;
    }), this.list);
  }

  /** The line of one reading, once there are two to join. */
  private line(key: Metric['key']) {
    const values = this.record.samples.map(sample => sample[key]);
    if (values.filter(value => value !== null).length < 2) return nothing;
    const line = this.lines[key] ??= chartFor(plot(values)!.lines);
    line.ariaHidden = 'true';
    return line;
  }
}
