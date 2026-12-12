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
  { key: 'money', title: 'Road budget', format: dollars },
  { key: 'happiness', title: 'Happiness', format: n => `${n}%`, empty: 'No residents' },
];

const svg = 'http://www.w3.org/2000/svg';

export function chartFor(lines: Point[][], hasLatest: boolean) {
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
