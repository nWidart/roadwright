import type { Point, Sample } from './history';
import { dollars } from './pay';

export type Metric = {
  key: Exclude<keyof Sample, 'clock'>;
  title: string;
  format: (n: number) => string;
  empty?: string;
};

export const metrics: Metric[] = [
  { key: 'trips', title: 'Average trip time', format: n => `${n} s`, empty: 'No completed trips' },
  { key: 'queues', title: 'In queues', format: n => `${n} vehicle${n === 1 ? '' : 's'}` },
  { key: 'money', title: 'Town budget', format: dollars },
  { key: 'happiness', title: 'Happiness', format: n => `${n}%`, empty: 'No residents' },
  { key: 'people', title: 'Population', format: n => n.toLocaleString() },
  { key: 'vehicles', title: 'Vehicles on the road', format: n => n.toLocaleString() },
];

const svg = 'http://www.w3.org/2000/svg';

export function chartFor(lines: Point[][]) {
  const chart = document.createElementNS(svg, 'svg');
  chart.setAttribute('viewBox', '-4 -4 208 40');
  chart.setAttribute('preserveAspectRatio', 'none');
  chart.setAttribute('class', 'trend');
  chart.ariaHidden = 'true';
  const path = document.createElementNS(svg, 'path');
  // A line of zero length with round ends marks an isolated reading.
  path.setAttribute('d', lines.map(line =>
    'M' + line.map(({ x, y }) => `${x},${y}`).join(' ') + (line.length === 1 ? 'l0 0' : '')
  ).join(' '));
  chart.append(path);
  return chart;
}
