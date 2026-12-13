import { html, render } from 'lit-html';
import { element } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import { dollars, finances, quote } from './finance';
import type { Line, Plan } from './map';
import { dailyCost, departures, duration, gap, intervals, peak, periodAt, time, type Period, type Service } from './timetable';
import './schedule.css';

const hours = Array.from({ length: 24 }, (_, i) => i);
const presets = [[0], [6, 16, 20], [6, 10, 16, 20], [6, 10, 16, 20, 23]];
const names = [['All day'], ['Daytime', 'Evening', 'Night'], ['Morning', 'Daytime', 'Evening', 'Night'],
  ['Morning', 'Daytime', 'Evening', 'Late', 'Night']];

interface Day {
  hourly: [boarded: number, missed: number, peak: number][];
}

function demand(history: Day[], shifts: number[]) {
  const riders = hours.map(h => history.reduce((n, d) => n + d.hourly[h][0] + d.hourly[h][1], 0));
  const loads = hours.map(h => Math.max(0, ...history.map(d => d.hourly[h][2])));
  return { loads, values: riders.some(Boolean) ? riders : shifts, measured: riders.some(Boolean) };
}

function timetable(plan: Plan, stops: string[], trips: number[], reverse: boolean) {
  const route = reverse ? [...stops].reverse() : stops;
  let elapsed = 0;
  return html`<div class="trip-scroll" tabindex="0">
    <table aria-label="Projected stop times">
      <thead><tr><th>Stop</th>${trips.map((_, i) => html`<th>Trip ${i + 1}</th>`)}</tr></thead>
      <tbody>${route.map((stop, i) => {
        if (i) elapsed += plan.legs[(reverse ? stops.length - 1 : 0) + i - 1];
        return html`<tr><th title=${stop}>${stop}</th>${trips.map(t => html`<td>${time(t + elapsed * 6)}</td>`)}</tr>`;
      })}</tbody>
    </table>
  </div>`;
}

interface Options {
  name: string;
  colour: string;
  stops: string[];
  plan: Plan;
  service: Service;
  line?: Line;
  draft: boolean;
  apply(service: Service): void;
}

export function scheduleEditor(sim: Sim) {
  const dialog = element('dialog', { id: 'bus-schedule', className: 'card stats-window' });
  dialog.setAttribute('aria-labelledby', 'schedule-title');
  document.body.append(dialog);

  function show({ name, colour, stops, plan, service, line, draft, apply }: Options) {
    const f = finances(sim);
    const history: Day[] = line ? JSON.parse(sim.bus_history(line.id)) : [];
    const { values, measured, loads } = demand(history, plan.shifts);
    const highest = Math.max(...values);
    const legend = measured ? 'Boardings + missed trips · ' + history.length + (history.length === 1 ? ' day' : ' days')
      : 'Estimated shift starts and ends within reach';
    function describe(text: string) {
      dialog.querySelector('.demand-reading')!.textContent = text;
    }
    const current = line?.hour ?? Number(sim.clock().match(/(\d+):/)?.[1]);
    let periods: Period[] = service.periods.length ? structuredClone(service.periods)
      : presets[2].map(start => [start, service.fleet]);
    let interval = service.interval;
    let reverse = false;
    let byGap = false;
    let error = '';
    dialog.style.setProperty('--line', colour);

    function change(next: Period[]) {
      periods = next;
      error = '';
      draw();
    }

    function preset(starts: number[]) {
      if (starts.length === periods.length) return;
      change(starts.map(start => [start, starts.length === 1 ? peak(periods) : periods[periodAt(periods, start)][1]]));
    }

    function matchDemand() {
      const fleet = Math.min(Math.max(1, peak(periods)), Math.ceil(plan.seconds / interval));
      const weights = periods.map((_, i) => Math.max(...values.filter((_, h) => periodAt(periods, h) === i)));
      change(periods.map(([start], i) => [start, Math.max(1, Math.ceil(weights[i] * fleet / highest))]));
    }

    function draw() {
      const fleet = peak(periods);
      const cost = quote(f, fleet, line?.paused ? 0 : line?.buses.length);
      const daily = dailyCost(periods, fleet, f.daily);
      const limit = Math.max(1, Math.ceil(plan.seconds / interval));
      const active = periodAt(periods, current);
      const labels = names[presets.findIndex(p => p.length === periods.length)];
      const trips = departures(periods, plan.seconds, interval, reverse ? plan.times.at(-1)! : 0);
      const save = () => {
        try {
          apply({ fleet, interval, periods: periods.length === 1 ? [] : periods });
          dialog.close();
        } catch (e) {
          error = (e as Error).message;
          draw();
        }
      };
      render(html`
        <header class="ui-row">
          <div><h2 id="schedule-title">Service schedule</h2>
            <strong>${name}</strong> · ${stops.length} stops · ${duration(plan.seconds)} round trip</div>
          <button class="ui-icon" aria-label="Close schedule" autofocus @click=${() => dialog.close()}>×</button>
        </header>
        <div class="schedule-grid">
          <section>
            <div class="ui-row"><h3>Periods</h3>
              <div class="ui-segments" role="group" aria-label="Periods">
                ${presets.map(p => html`<button aria-label=${p.length === 1 ? 'All day' : p.length + ' periods'}
                  aria-pressed=${p.length === periods.length} @click=${() => preset(p)}>${p.length === 1 ? 'All day' : p.length}</button>`)}
              </div>
            </div>
            <div class="ui-row"><h3>Set by</h3>
              <div class="ui-segments" role="group" aria-label="Set by">
                ${['Buses', 'Gap'].map((label, i) => html`<button aria-pressed=${byGap === !!i}
                  @click=${() => { byGap = !!i; draw(); }}>${label}</button>`)}
              </div>
            </div>
            <div class="period-head"><span>Starts</span><span>${byGap ? 'Gap' : 'Buses'}</span><span>${byGap ? 'Buses' : 'Est. gap'}</span></div>
            ${periods.map(([start, count], i) => {
              const label = labels[i].toLowerCase();
              const capped = count >= limit;
              const every = count ? duration(gap(plan.seconds, count, interval)) : 'Off';
              const step = (direction: number) => {
                const delta = byGap ? -direction : direction;
                const action = byGap ? (direction > 0 ? 'Increase ' : 'Reduce ') + label + ' gap'
                  : (delta > 0 ? 'Add ' : 'Remove ') + label + ' bus';
                const next = byGap && delta < 0 && count > limit ? limit - 1 : count + delta;
                return html`<button aria-label=${action} ?disabled=${delta > 0 ? count >= 6 || capped : count === 0}
                  @click=${() => { periods[i][1] = next; change(periods); }}>${direction > 0 ? '+' : '−'}</button>`;
              };
              return html`<div class="period-row" data-current=${active === i} data-capped=${capped}>
                <div><strong>${labels[i]}</strong>${periods.length === 1 ? null : html`
                  <select aria-label="Start of ${label}" @change=${(e: Event) => {
                    periods[i][0] = Number((e.target as HTMLSelectElement).value);
                    change(periods);
                  }}>${hours.filter(h => h > (periods[i - 1]?.[0] ?? -1) && h < (periods[i + 1]?.[0] ?? 24))
                    .map(h => html`<option value=${h} .selected=${h === start}>${time(h * 60)}</option>`)}</select>
                `}</div>
                <div class="ui-stepper">${step(-1)}<b>${byGap ? every : count}</b>${step(1)}</div>
                <strong>${byGap ? count : every}${capped ? html`<small>At limit</small>` : null}</strong>
              </div>`;
            })}
            <p>${fleet >= limit ? 'The minimum gap limits service. Extra buses won’t shorten the wait.'
              : 'Each period runs until the next starts. Set 0 buses for no service.'}</p>
            <h3>Minimum gap at stop 1</h3>
            <div class="ui-segments" aria-label="Minimum departure gap" role="group">
              ${intervals.map(t => html`<button aria-pressed=${interval === t}
                @click=${() => { interval = t; change(periods); }}>${duration(t)}</button>`)}
            </div>
          </section>
          <section>
            <div class="ui-row"><h3>Hourly demand</h3>
              <button ?disabled=${!highest} title="Spread the current peak fleet across periods by demand"
                @click=${matchDemand}>Match demand</button>
            </div>
            <p class="demand-reading">${legend}</p>
            <div class="hourly-chart" @pointerleave=${() => describe(legend)} @focusout=${() => describe(legend)}>
              ${values.map((v, h) => {
                const i = periodAt(periods, h);
                const info = time(h * 60) + ' · ' + v + (measured ? ' trips · Peak load ' + Math.round(100 * loads[h] / line!.seats) + '%' : ' shifts');
                const inspect = () => describe(info + ' · ' + labels[i]);
                return html`<button aria-label=${info} data-current=${i === active}
                  @pointerenter=${inspect} @focus=${inspect} @click=${inspect}>
                  <span style="height:${100 * v / (highest || 1)}%"></span>
                </button>`;
              })}
              ${highest ? null : html`<p>No commuters in reach yet</p>`}
            </div>
            <div class="hourly-axis">${[0, 6, 12, 18, 24].map(h => html`<span>${String(h).padStart(2, '0')}:00</span>`)}</div>
            <div class="service-strip" aria-label="Buses by hour">${hours.map(h => {
              const i = periodAt(periods, h);
              const [start, count] = periods[i];
              const next = periods[i + 1]?.[0] ?? (h < start ? periods[0][0] : 24);
              return !h || h === start ? html`<span style="flex:${next - h}" data-current=${i === active}
                title="${labels[i]} · ${count} buses">${count || 'Off'}${count && next - h >= 4
                  ? count === 1 ? ' bus' : ' buses' : ''}</span>` : null;
            })}</div>
            <div class="ui-row"><h3>Projected times</h3>
              <select aria-label="Direction" @change=${(e: Event) => {
                reverse = (e.target as HTMLSelectElement).value === '1'; draw();
              }}>
                <option value="0" .selected=${!reverse}>To ${stops.at(-1)}</option>
                <option value="1" .selected=${reverse}>To ${stops[0]}</option>
              </select>
            </div>
            ${trips.length ? timetable(plan, stops, trips, reverse) : html`<p>No departures in this direction.</p>`}
            <p>From the first period of the day. Traffic and returning buses can change these times.</p>
          </section>
        </div>
        <footer class="ui-actions">
          <div aria-live="polite">
            <strong>Peak ${fleet} ${fleet === 1 ? 'bus' : 'buses'}${f.free ? '' : ' · ' + dollars(daily) + '/day'}</strong>
            ${error || !fleet ? html`<p role="alert">${error || 'Run at least one bus in one period.'}</p>`
              : line?.paused ? html`<p>Fleet assigned on resume</p>` : f.free ? null
              : html`<p data-short=${cost.short}>${cost.changes || 'Same fleet'} · ${draft ? cost.onSave : cost.payment}</p>`}
          </div>
          <button @click=${() => dialog.close()}>Cancel</button>
          <button class="ui-primary" ?disabled=${!fleet || (!draft && !line?.paused && cost.short)}
            @click=${save}>${draft ? 'Use schedule' : 'Save schedule'}</button>
        </footer>`, dialog);
    }
    draw();
    dialog.showModal();
    dialog.scrollTop = 0;
  }
  return { dialog, show };
}
