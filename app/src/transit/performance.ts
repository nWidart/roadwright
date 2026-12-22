import { html, render } from 'lit-html';
import { dollars, signed } from './finance';
import { element } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import { colourOf, ink } from './manager';
import type { Line, Station, Stop } from './map';
import { stationIndex } from './stops';
import './performance.css';

interface Pressure {
  stop: number;
  full: number;
  left: number;
  missed: number;
  missedConnections: number;
}

interface ServiceDay {
  day: number;
  partial: boolean;
  fares: number | null;
  funding: number | null;
  costs: number | null;
  partialFinances: boolean;
  from: string | null;
  boarded: number;
  shopping: number;
  completed: number;
  avgWait: number | null;
  cars: number | null;
  connections: number;
  missedConnections: number;
  missed: number;
  departures: number;
  full: number;
  left: number;
  pressure: Pressure[];
}

const measures = [
  ['boarded', 'Boardings', (d: ServiceDay) => `${d.connections} from another line`],
  ['completed', 'Completed trips', () => 'At the destination door'],
  ['cars', 'Est. car trips avoided', (d: ServiceDay) => d.cars === null ? 'Missing departure data' : 'Excludes walkable trips'],
  ['avgWait', 'Average wait', (d: ServiceDay) => `${d.missed} gave up waiting`],
  ['full', 'Full departures', (d: ServiceDay) => `${d.departures} departures · ${d.left} left behind`],
  ['missedConnections', 'Missed connections', (d: ServiceDay) => `${d.connections} connections made`],
] as const;

function charts(history: ServiceDay[], selected: ServiceDay, choose: (day: ServiceDay) => void) {
  return html`<div class="bus-charts">
    ${measures.map(([key, title, caption]) => {
      const wait = key === 'avgWait';
      const format = (day: ServiceDay) => {
        const value = day[key];
        if (value === null) return '—';
        if (!wait) return String(value);
        return value > 0 && value * 6 < 1 ? '<1' : String(Math.round(value * 6));
      };
      const peak = Math.max(...history.map(d => d[key] ?? 0));
      return html`<article>
        <div class="ui-row"><h3>${title}</h3>
          <strong>${format(selected)}${wait && selected[key] !== null ? ' min' : ''}</strong></div>
        <p>${caption(selected)}</p>
        ${history.length === 1 ? null : html`
          <div class="bus-bars">
            ${history.map(d => {
              const value = d[key];
              const label = `Day ${d.day}, ${title}: ${value === null ? 'unavailable' : format(d) + (wait ? ' min' : '')}`;
              return html`<button tabindex="-1" aria-label=${label} title=${label}
                aria-pressed=${d === selected} @click=${() => choose(d)}>
                ${format(d)}
                <span><i style="height:${value ? 100 * value / peak : 0}%"></i></span>
                <small>${d.day}${d.partial || d === history.at(-1) ? '*' : ''}</small>
              </button>`;
            })}
          </div>`}
      </article>`;
    })}
  </div>`;
}

function pressure(line: Line, day: ServiceDay, today: boolean, stations: Map<string, Station>, locate: (stop: Stop) => void) {
  const rows = line.stops.map((pos, stop) => {
    const p = day.pressure.find(row => row.stop === stop);
    return { pos, stop, waiting: today ? line.waiting[stop] : 0, full: p?.full ?? 0,
      left: p?.left ?? 0, missed: p?.missed ?? 0, connections: p?.missedConnections ?? 0 };
  }).filter(r => r.waiting || r.full || r.missed)
    .sort((a, b) => b.left - a.left || b.missed - a.missed || b.waiting - a.waiting || b.full - a.full);
  return html`<section class="bus-pressure">
    <h3>Stop pressure · Day ${day.day}</h3>
    ${rows.length ? rows.map(r => {
      const name = stations.get(r.pos.toString())!.name;
      return html`<button @click=${() => locate(r.pos)}>
        <b>${r.stop + 1}</b><strong>${name}</strong>
        <span>${[
          r.waiting && `${r.waiting} waiting now`, r.full && `${r.full} full`, r.left && `${r.left} left behind`,
          r.missed && `${r.missed} gave up`, r.connections && `${r.connections} missed a connection`,
        ].filter(Boolean).join(' · ')}</span>
        <em>Find stop</em>
      </button>`;
    }) : html`<p>${day.departures ? 'No full buses or timeouts at current stops.' : 'No departures recorded.'}</p>`}
  </section>`;
}

const guide = html`<details>
  <summary>How we count</summary>
  <p>Every boarding counts, including the second bus. Only the final line gets a completed trip when the rider reaches the door.
    We estimate one car trip avoided per completed trip if a driving route existed and walking the whole way was unavailable at departure.</p>
  <p>Wait runs from reaching the queue to boarding, in game minutes. Giving up counts separately.
    A connection is made on the second boarding and missed only when that wait times out.</p>
  <p>Full buses count each time they leave a stop with no seats free. Left behind counts riders still waiting in that direction each time.
    Line totals include former stops. Only current stops appear below the charts.</p>
</details>`;

export function busPerformance(sim: Sim, locate: (id: number, stop: Stop) => void) {
  const dialog = element('dialog', { id: 'bus-performance', className: 'card stats-window' });
  dialog.setAttribute('aria-labelledby', 'bus-performance-title');
  dialog.setAttribute('closedby', 'any');
  document.body.append(dialog);

  function show(id: number) {
    const lines: Line[] = JSON.parse(sim.bus_lines());
    const stations = stationIndex(JSON.parse(sim.bus_stops()), lines);
    const close = () => dialog.close();

    function select(line: Line | undefined, date?: number) {
      const history: ServiceDay[] = line ? JSON.parse(sim.bus_history(line.id)) : [];
      draw(line, history, history.find(d => d.day === date) ?? history.at(-1));
    }

    function draw(line: Line | undefined, history: ServiceDay[], selected?: ServiceDay) {
      const choose = (d: ServiceDay) => draw(line, history, d);
      render(html`
        <header class="ui-row">
          <h2 id="bus-performance-title">Bus performance</h2>
          ${selected ? html`
            <select aria-label="Bus line" @change=${(e: Event) => {
              select(lines[(e.target as HTMLSelectElement).selectedIndex], selected.day);
            }}>
              ${lines.map(l => html`<option value=${l.id} .selected=${l === line}>${l.id} · ${l.name}</option>`)}
            </select>
            <select aria-label="Game day" @change=${(e: Event) => choose(history[(e.target as HTMLSelectElement).selectedIndex])}>
              ${history.map(d => html`<option value=${d.day} .selected=${d === selected}>
                Day ${d.day}${d === history.at(-1) ? ' · so far' : d.partial ? ' · partial' : ''}
              </option>`)}
            </select>` : null}
          <button class="ui-icon" aria-label="Close bus performance" autofocus @click=${close}>×</button>
        </header>
        ${selected && line ? html`<div class="bus-readings" style="--line:${ink(colourOf(line))}">
          <p>${line.paused ? 'Paused · ' : line.broken ? 'No route · ' : ''}
            ${line.buses.length} ${line.buses.length === 1 ? 'bus' : 'buses'} · ${line.stops.length} stops ·
            ${line.boarded} total boardings · ${line.completed} completed · ${line.missed} gave up waiting</p>
          ${selected.fares === null || selected.funding === null || selected.costs === null
            ? html`<p>Financial records start after this day.</p>`
            : html`<div class="line-money">
              <span>Fares <b>${dollars(selected.fares)}</b></span>
              <span>Funding <b>${dollars(selected.funding)}</b></span>
              <span>Running costs <b>${dollars(selected.costs)}</b></span>
              <span>Operating result <b data-loss=${selected.fares + selected.funding < selected.costs}>${signed(selected.fares + selected.funding - selected.costs)}</b></span>
            </div><p>${selected.partialFinances ? 'Recorded since loading. ' : ''}Riders pay once. Each line earns funding at drop-off. Purchases are in City finances.</p>`}
          ${sim.generated_play() ? html`<p>Day ${selected.day} · ${selected.boarded - selected.shopping} commute boardings ·
            ${selected.shopping} shopping boardings, including returns and transfers. Only commutes earn funding.</p>
            <p>The $6 bonus depends on reaching the final stop within twice the empty-road drive plus 10 s.
            Shift attendance depends on reaching work. Commute ratings include both walks, waits and transfers.
            Less frequent buses get no extra allowance.</p>` : null}
          ${charts(history, selected, choose)}
          <p>${selected.from ? 'Recording began at ' + selected.from + '. ' : ''}
            ${history.length === 1 ? 'Daily comparisons start at midnight. Close this window to let time pass.'
              : 'Select a bar to compare days. * Partial day.'} A dash means no reading.</p>
          ${pressure(line, selected, selected === history.at(-1), stations, stop => { close(); locate(line.id, stop); })}
          ${guide}
        </div>` : html`<p>Start a bus line to track its performance.</p>`}`, dialog);
    }
    select(lines.find(l => l.id === id) ?? lines[0]);
    dialog.showModal();
    dialog.scrollTop = 0;
  }
  return { dialog, show };
}
