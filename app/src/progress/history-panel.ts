import { desktop } from '../desktop';
import { element, find } from '../dom';
import { plot, TownHistory, type Point, type Sample } from './history';
import { dollars } from './pay';
import { steps_per_day, type Sim } from '../pkg/sim_wasm.js';
import './history.css';

type Metric = {
  key: Exclude<keyof Sample, 'clock'>;
  title: string;
  format: (n: number) => string;
  empty?: string;
};

const metrics: Metric[] = [
  { key: 'trips', title: 'Average trip time', format: n => `${n} s`, empty: 'No completed trips' },
  { key: 'queues', title: 'In queues', format: n => `${n} vehicle${n === 1 ? '' : 's'}` },
  { key: 'money', title: 'Road budget', format: dollars },
  { key: 'happiness', title: 'Happiness', format: n => `${n}%`, empty: 'No residents' },
];

const svg = 'http://www.w3.org/2000/svg';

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

function chartFor(lines: Point[][], hasLatest: boolean) {
  const chart = document.createElementNS(svg, 'svg');
  chart.setAttribute('viewBox', '-4 -4 208 40');
  chart.setAttribute('preserveAspectRatio', 'none');
  const path = document.createElementNS(svg, 'path');
  // A line of zero length with round ends marks an isolated reading.
  path.setAttribute('d', lines.map(line =>
    'M' + line.map(({ x, y }) => `${x},${y}`).join(' ') + (line.length === 1 ? 'l0 0' : '')
  ).join(' '));
  chart.append(path);
  if (hasLatest) {
    const point = lines.at(-1)!.at(-1)!;
    const dot = document.createElementNS(svg, 'circle');
    dot.setAttribute('cx', String(point.x));
    dot.setAttribute('cy', String(point.y));
    dot.setAttribute('r', '3.5');
    chart.append(dot);
  }
  return chart;
}

export class HistoryPanel {
  private panel = find('#town-history');
  private summary = find('#overview-button');
  private history = find('#history-button');
  private record?: TownHistory;

  constructor(sim: Sim, private showClock: (clock?: string) => void) {
    const resize = () => {
      this.show(false);
      this.record = desktop.matches ? new TownHistory(sim, steps_per_day()) : undefined;
    };
    resize();
    desktop.addEventListener('change', resize);
    this.summary.onclick = () => this.show(false);
    this.history.onclick = () => this.show(true);
  }

  show(history: boolean) {
    if (!this.record || this.panel.hidden === !history) return;
    this.panel.hidden = !history;
    this.summary.ariaPressed = String(!history);
    this.history.ariaPressed = String(history);
    if (history) {
      this.showClock();
      this.draw();
    }
  }

  step() {
    if (this.record?.step() && !this.panel.hidden) {
      this.showClock(this.record.samples.at(-1)!.clock);
      this.draw();
    }
  }

  private draw() {
    const samples = this.record!.samples;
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
