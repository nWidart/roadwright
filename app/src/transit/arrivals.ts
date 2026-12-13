import { html } from 'lit-html';
import type { Sim } from '../pkg/sim_wasm.js';
import { duration, resumes } from './timetable';
import { colourOf, ink } from './manager';
import type { Line, Station } from './map';

interface Visit {
  line: number;
  bus: number;
  towards: string;
  seconds: number;
  here: boolean;
  starts: boolean;
  queue: [string, number][];
}

function estimate(visit: Visit) {
  if (visit.here) return 'Here';
  if (visit.seconds < 1 / 6) return visit.starts ? 'Now' : 'Due';
  return '≈ ' + duration(visit.seconds);
}

function arrivals(sim: Sim, stop: Station) {
  const visits: Visit[] = JSON.parse(sim.bus_arrivals(stop.id));
  return visits.map(visit => {
    const line = stop.lines.find(l => l.id === visit.line)!;
    const load = line.buses[visit.bus].load;
    const time = estimate(visit);
    return { ...visit, line, time, seats: load + '/' + line.seats };
  });
}

function inactive(line: Line) {
  if (line.broken) return 'No route';
  if (line.paused) return 'Paused';
  return line.scheduled ? 'No estimate' : 'From ' + resumes(line.periods, line.hour);
}

export function stopSummary(sim: Sim, stop: Station) {
  const next = arrivals(sim, stop)[0];
  const waiting = stop.waiting + ' waiting';
  if (!next) {
    const first = stop.lines[0];
    const extra = stop.lines.length > 1 ? ' +' + (stop.lines.length - 1) : '';
    return { detail: first ? first.name + ' · ' + inactive(first) + extra : 'Unassigned bus stop', status: waiting };
  }
  return {
    detail: next.line.name + ' → ' + next.towards,
    status: (next.starts ? 'Starts ' : '') + next.time + ' · ' + next.seats + ' aboard · ' + waiting,
  };
}

function badge(line: Line) {
  return html`<b class="line-number" style="--line:${ink(colourOf(line))}">${line.id}</b>`;
}

export function timetable(sim: Sim, stop: Station) {
  if (!stop.lines.length) return html`<p class="bus-tip">Unassigned stop · Start a line here or add this stop to a route.</p>`;
  const visits = arrivals(sim, stop);
  const missing = stop.lines.filter(l => !visits.some(v => v.line === l));
  return html`
    <table class="station-board" aria-label="Next arrivals">
      <thead><tr><th>Towards</th><th>On board</th><th>Next arrival</th></tr></thead>
      <tbody>
        ${visits.map(v => html`
          <tr>
            <td><div>${badge(v.line)}
              <span><strong>${v.towards}</strong><small>${v.line.name} · Bus ${v.bus + 1}</small></span>
            </div></td>
            <td>${v.seats}</td>
            <td class="arrival-time">${v.starts ? html`<small>Starts</small>` : null}${v.time}</td>
          </tr>`)}
        ${missing.map(line => html`
          <tr>
            <td><div>${badge(line)}${line.name}</div></td>
            <td colspan="2">${inactive(line)}</td>
          </tr>`)}
      </tbody>
    </table>
    <div class="station-queue">
      <div class="ui-row">
        <strong>${stop.waiting ? stop.waiting + ' waiting' : 'Nobody waiting'}</strong>
        <span>${stop.transfers} ${stop.transfers === 1 ? 'transfer' : 'transfers'}</span>
      </div>
      ${visits.map(v => v.queue.map(([name, count]) => html`
        <div>${badge(v.line)}<span>To ${name}</span><b>${count}</b></div>`))}
    </div>`;
}
