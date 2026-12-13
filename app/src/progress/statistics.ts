import { element, find, setText } from '../dom';
import { chartFor, metrics, type Metric } from './charts';
import { plot, type TownHistory } from './history';
import './statistics.css';

const charts: Metric[] = [
  ...metrics,
  { key: 'people', title: 'Population', format: n => n.toLocaleString() },
  { key: 'vehicles', title: 'Vehicles on the road', format: n => n.toLocaleString() },
];

export function setupStatistics(record: TownHistory, showMap: () => void) {
  const dialog = find<HTMLDialogElement>('#statistics');
  const grid = find('#statistics-charts');
  const slider = find<HTMLInputElement>('#reading');
  const ranges = dialog.querySelectorAll<HTMLButtonElement>('header button[value]');
  let hours = 24;

  function draw() {
    // Include both ends of the interval. Never extend a new town's record.
    const samples = record.samples.slice(-(hours * 2 + 1));
    const last = samples.length - 1;
    slider.max = String(last);
    slider.disabled = !last;
    const updates: ((index: number) => void)[] = [];
    function read(index: number) {
      const sample = samples[index];
      slider.value = String(index);
      slider.ariaValueText = sample.clock;
      setText(find('#reading-time'), sample.clock);
      // The SVG has four units of padding at either end of a 200-unit plot.
      const x = last ? 200 * index / last : 200;
      grid.style.setProperty('--reading', `${100 * (x + 4) / 208}%`);
      for (const update of updates) update(index);
    }
    grid.replaceChildren(...charts.map(({ key, title, format, empty }) => {
      const card = element('article', { className: key });
      const value = element('strong');
      card.append(element('h3', { textContent: title }), value);
      const readings = samples.map(sample => sample[key]);
      const graph = plot(readings);
      const dot = element('i');
      updates.push(index => {
        const reading = readings[index];
        setText(value, reading === null ? empty! : format(reading));
        const point = graph?.points[index];
        dot.hidden = !point;
        if (point) dot.style.top = `${100 * (point.y + 4) / 40}%`;
      });
      if (graph) {
        const area = element('div');
        const chart = chartFor(graph.lines, false);
        chart.ariaHidden = 'true';
        area.append(chart, dot);
        area.onpointermove = area.onpointerdown = event => {
          const box = area.getBoundingClientRect();
          const fraction = ((event.clientX - box.left) / box.width * 208 - 4) / 200;
          read(Math.round(Math.min(1, Math.max(0, fraction)) * last));
        };
        card.append(area, element('small', {
          textContent: !last ? 'First reading' : graph.low === graph.high && !readings.includes(null) ? 'Steady' :
            `Low ${format(graph.low)} · High ${format(graph.high)}`,
        }));
      } else {
        card.append(element('small', { textContent: 'No readings in this period' }));
      }
      return card;
    }));
    slider.oninput = () => read(slider.valueAsNumber);
    read(last);
    find('#reading-range').replaceChildren(
      element('span', { textContent: samples[0].clock }),
      element('span', { textContent: last ? samples[last].clock : 'First reading' }),
    );
    setText(find('#reading-help'), last
      ? 'Point at a chart or move the slider to compare readings. Trips include deliveries. Queues count vehicles below 1 m/s with a turn ahead.'
      : 'The next point appears after 30 game minutes. Close this window to let time pass.');
  }

  for (const control of document.querySelectorAll<HTMLElement>('[data-statistics]')) {
    control.onclick = () => {
      draw();
      dialog.showModal();
      dialog.scrollTop = 0;
    };
  }
  for (const button of ranges) {
    button.onclick = () => {
      hours = Number(button.value);
      for (const choice of ranges) choice.ariaPressed = String(choice === button);
      draw();
    };
  }
  find('#statistics [autofocus]').onclick = () => dialog.close();
  for (const button of dialog.querySelectorAll<HTMLButtonElement>('footer button')) {
    button.onclick = () => {
      dialog.close();
      find<HTMLInputElement>(`input[name=overlay][value="${button.value}"]`).click();
      showMap();
    };
  }
  return dialog;
}
