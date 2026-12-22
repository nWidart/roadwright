// The town's numbers in the overview. Each has its line since the town was
// opened, and is a button for the map layer that shows where it comes from.

import { html, nothing, render } from 'lit-html';
import { find } from '../dom';
import { plot, TownHistory } from './history';
import { chartFor, type Metric } from './charts';
import type { Layer } from '../map/overlay-bands';
import { setupStatistics } from './statistics';
import { steps_per_day, type Sim } from '../pkg/sim_wasm.js';

interface Vital {
  title: string;
  value: string;
  /** What the number means, or what changed it. */
  note?: string;
  /** The map layer behind the number. */
  layer: Layer;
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

  constructor(private sim: Sim, private choose: (layer: Layer | 'none') => void, showMap: () => void) {
    this.record = new TownHistory(sim, steps_per_day());
    this.statistics = setupStatistics(this.record, showMap);
  }

  /** Called once after each simulation step. */
  step() {
    if (!this.record.step()) return;
    this.lines = {};
    this.shown = '';
  }

  /** Brings the open overview up to date. `overlay` is the layer on the map
   *  now. */
  show(overlay: Layer | 'none') {
    const [, , , commute, drive, happy, , workers, jobs, left, moved] = this.sim.glance();
    const queued = this.sim.queued_vehicles();
    const vitals: Vital[] = [
      { title: 'Happiness', key: 'happiness', layer: 'mood',
        value: happy < 0 ? '–' : `${Math.round(happy * 100)}%`,
        note: left ? `${left} moved out, bored, in the last day` : happy < 0 ? 'No residents' : undefined },
      { title: 'Average trip', key: 'trips', layer: 'traffic',
        value: drive < 0 ? '–' : `${Math.round(drive)} s`,
        note: drive < 0 ? 'No completed trips' : commute < 0 ? undefined : `${commute.toFixed(1)}× empty-road time` },
      { title: 'On the road', key: 'vehicles', layer: 'usage',
        value: `${this.sim.vehicle_count()} cars`, note: queued ? `${queued} in queues` : undefined },
      { title: 'Jobs filled', layer: 'access',
        value: `${workers} of ${jobs}`,
        note: moved ? `${moved} changed job for a quicker drive in the last day` : undefined },
    ];
    const text = JSON.stringify([vitals, overlay]);
    if (text === this.shown) return;
    this.shown = text;
    render(vitals.map(({ title, value, note, layer, key }) => {
      const on = overlay === layer;
      return html`<li><button type="button" aria-pressed=${on} title=${on ? 'Hide on the map' : 'Show on the map'}
        @click=${() => this.choose(on ? 'none' : layer)}>
        <span>${title}${note ? html`<small>${note}</small>` : nothing}</span>
        ${key ? this.line(key) : nothing}
        <strong>${value}</strong>
        ${layers}
      </button></li>`;
    }), this.list);
  }

  /** The line of one reading, once there are two to join. */
  private line(key: Metric['key']) {
    const values = this.record.samples.map(sample => sample[key]);
    if (values.filter(value => value !== null).length < 2) return nothing;
    return this.lines[key] ??= chartFor(plot(values)!.lines);
  }
}
