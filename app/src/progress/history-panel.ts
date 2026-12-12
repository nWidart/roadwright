import { element, find } from '../dom';
import { plot, TownHistory, type Sample } from './history';
import { chartFor, metrics, type Metric } from './charts';
import { setupStatistics } from './statistics';
import { steps_per_day, type Sim } from '../pkg/sim_wasm.js';
import './history.css';

function trend(samples: Sample[], { key, title, format, empty }: Metric) {
  const values = samples.map(sample => sample[key]);
  const graph = plot(values);
  const latest = values[values.length - 1];
  const current = latest === null ? empty : format(latest);
  const row = element('div', { className: key });
  const heading = element('p');
  heading.append(element('strong', { textContent: title }), element('span', { textContent: current }));
  row.append(heading);
  if (!graph) return row;

  const { low, high, lines } = graph;
  const start = values[0] === null ? 'No reading at the start' : `Started at ${format(values[0])}`;
  row.setAttribute('role', 'img');
  row.ariaLabel = `${title}. ${start}. Latest ${current}. Low ${format(low)}. High ${format(high)}.`;
  const scale = element('div', { className: 'scale' });
  scale.append(element('span', { textContent: high.toLocaleString() }));
  if (low !== high) scale.append(element('span', { textContent: low.toLocaleString() }));

  row.append(scale, chartFor(lines, latest !== null));
  return row;
}

export class HistoryPanel {
  private panel = find('#town-history');
  private summary = find('#overview-button');
  private history = find('#history-button');
  private record: TownHistory;
  readonly statistics: HTMLDialogElement;

  constructor(sim: Sim, private showClock: (clock?: string) => void, showMap: () => void) {
    this.record = new TownHistory(sim, steps_per_day());
    this.statistics = setupStatistics(this.record, showMap);
    this.summary.onclick = () => this.show(false);
    this.history.onclick = () => this.show(true);
  }

  show(history: boolean) {
    if (this.panel.hidden === !history) return;
    this.panel.hidden = !history;
    this.summary.ariaPressed = String(!history);
    this.history.ariaPressed = String(history);
    if (history) {
      this.showClock();
      this.draw();
    }
  }

  step() {
    if (this.record.step() && !this.panel.hidden) {
      this.showClock(this.record.samples.at(-1)!.clock);
      this.draw();
    }
  }

  private draw() {
    const samples = this.record.samples;
    const start = samples[0].clock;
    const end = samples.at(-1)!.clock;
    this.panel.replaceChildren(
      element('strong', { textContent: samples.length === 1 ? `First reading · ${start}` : `${start} – ${end}` }),
      element('p', { textContent: 'Every 30 game minutes · This session' }),
      ...metrics.map(metric => trend(samples, metric)),
      element('p', { textContent: 'Trips include recent commutes and deliveries. Queues count vehicles below 1 m/s with a turn ahead.' }),
    );
  }
}
