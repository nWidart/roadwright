import { html } from 'lit-html';
import { repeat } from 'lit-html/directives/repeat.js';
import { dollars, quote, signed, type Finances } from './finance';
import { dailyCost, duration, gap, resumes } from './timetable';
import type { Line, Plan, Station, Stop } from './map';

export const palette = [
  ['Teal', '#006e67'], ['Blue', '#255cc4'], ['Orange', '#b64a0c'], ['Violet', '#7741b5'],
  ['Rose', '#b9275b'], ['Green', '#39732e'], ['Indigo', '#454398'], ['Brown', '#895237'],
];

export const colourOf = (line: Line) => (line.colour ?? line.id - 1) % palette.length;
export const ink = (colour: number) => palette[colour][1];

const aboard = (line: Line) => line.buses.reduce((sum, b) => sum + b.load, 0);
const waiting = (line: Line) => line.waiting.reduce((a, b) => a + b, 0);
const columns = ['Name', 'Fleet', 'On board', 'Waiting'] as const;
type Column = typeof columns[number];
type Section = 'Fleet' | 'Stops' | 'Performance';
const scores = { Fleet: (line: Line) => line.paused ? 0 : line.buses.length, 'On board': aboard, Waiting: waiting };

interface Actions {
  refresh(): void;
  open(id: number): void;
  edit(line?: Line, copy?: boolean): void;
  remove(): void;
  pause(line: Line): void;
  move(from: number, to: number): void;
  locate(point: Stop): void;
  fit(): void;
  showDetails(): void;
  showPerformance(): void;
  schedule(line: Line): void;
}

export function lineManager(actions: Actions) {
  let sort: Column | undefined;
  let order = 1;
  let section: Section = 'Fleet';
  let solo = false;
  let destination = 0;
  let confirm: 'pause' | 'delete' | 'resume' | undefined;

  function setSort(column: Column) {
    order = column === sort ? -order : column === 'Name' ? 1 : -1;
    sort = column;
    actions.refresh();
  }

  function compare(a: Line, b: Line) {
    if (!sort) return a.id - b.id;
    const diff = sort === 'Name'
      ? a.name.localeCompare(b.name, undefined, { numeric: true })
      : scores[sort](a) - scores[sort](b);
    return order * diff || a.id - b.id;
  }

  function header() {
    return html`<h2>Line manager</h2>
      <button class="line-new" @click=${() => actions.edit()}>+ New line</button>`;
  }

  function list(lines: Line[], selected: Line) {
    return html`
      <div class="line-table">
        <div class="line-columns">${columns.map(c => html`
          <button aria-label="Sort by ${c.toLowerCase()}" @click=${() => setSort(c)}
            aria-pressed=${sort === c}>${c}${sort === c ? order === 1 ? ' ↑' : ' ↓' : ''}</button>
        `)}</div>
        <div class="line-rows">${repeat([...lines].sort(compare), l => l.id, l => html`
          <button class="line-pick" aria-pressed=${l.id === selected.id}
            @click=${() => actions.open(l.id)} style="--line: ${ink(colourOf(l))}">
            <span class="line-name"><b class="line-number">${l.id}</b>
              <span title=${l.name}>${l.name}${l.paused || l.broken
                ? html`<small>${l.paused ? 'Paused' : 'No route'}</small>` : null}</span>
            </span>
            <span>${l.paused ? 0 : l.buses.length}</span><span>${aboard(l)}</span><span>${waiting(l)}</span>
          </button>`)}</div>
      </div>`;
  }

  function transfer(lines: Line[], line: Line) {
    if (line.paused || line.buses.length < 2) return null;
    const targets = lines.filter(l => l.id !== line.id && !l.paused && !l.broken && l.buses.length < 6);
    if (!targets.length) return null;
    const bus = line.buses.length;
    const occupied = line.buses[bus - 1].load > 0;
    const target = targets.find(l => l.id === destination) ?? targets[0];
    return html`<div class="ui-row fleet-move">
        <label for="move-bus">Bus ${bus} to</label>
        <select id="move-bus" aria-label="Move bus to" @change=${(e: Event) => {
          destination = Number((e.target as HTMLSelectElement).value);
          actions.refresh();
        }}>${targets.map(l => html`<option value=${l.id} .selected=${l === target}>${l.name}</option>`)}</select>
        <button ?disabled=${occupied} @click=${() => actions.move(line.id, target.id)}>Move bus</button>
      </div>
      ${occupied ? html`<p class="bus-tip">Wait for Bus ${bus} to empty before moving it.</p>` : null}`;
  }

  function detail(lines: Line[], line: Line, plan: Plan, stations: Map<string, Station>, f: Finances) {
    if (section === 'Stops') return html`
      <div class="line-itinerary">
        ${line.stops.map((stop, i) => {
          const station = stations.get(stop.toString())!;
          return html`
            <button class="ui-row bus-stop" aria-label="Go to stop ${i + 1}" @click=${() => actions.locate(stop)}>
              <b>${i + 1}</b><strong>${station.name}</strong>
              <span>${i && plan.times[i] ? '+' + duration(plan.times[i]) : ''}</span>
              <span>${line.waiting[i]} waiting</span>
            </button>
            ${station.lines.filter(l => l.id !== line.id).map(l => html`
              <button class="transfer-link" style="--line:${ink(colourOf(l))}" @click=${() => actions.open(l.id)}>
                <span>↔</span> ${l.name}${l.paused ? ' · Paused' : l.broken ? ' · No route' : ''}
              </button>`)}`;
        })}
      </div>
      <p class="bus-tip">Estimated time from stop 1. Buses return in reverse order.</p>`;
    if (section === 'Performance') return html`
      <dl class="line-stats">
        <dt>Round trip</dt><dd>${plan.problem ? 'No route' : '≈ ' + duration(plan.seconds)}</dd>
        <dt>Direct reach</dt><dd>${plan.demand}</dd>
        <dt>Reach with one change</dt><dd>+${plan.connections}</dd>
        <dt>Seats occupied now</dt><dd>${aboard(line)} / ${line.seats * line.buses.length}</dd>
        <dt>Total boardings</dt><dd>${line.boarded}</dd>
        <dt>Total who gave up waiting</dt><dd>${line.missed}</dd>
      </dl>`;
    const daily = line.paused || line.broken ? 0 : dailyCost(line.periods, line.buses.length, f.daily);
    return html`
      <div class="ui-row">
        <b>${line.paused || line.broken ? 'Service paused' : line.scheduled + ' of ' + line.buses.length + ' scheduled'}</b>
        <button aria-haspopup="dialog" ?disabled=${!!plan.problem} @click=${() => actions.schedule(line)}>Schedule</button>
      </div>
      <div class="fleet-info">
        <div><b>Town fleet</b><span>${f.owned} owned · ${f.available} available</span></div>
        ${f.free ? null : html`<div><b>This line</b>
          <span>${dollars(daily)}/day · ${signed(line.result)} today</span>
        </div>`}
      </div>
      ${transfer(lines, line) ?? html`<p class="bus-tip">${line.paused ? `Resume to assign ${line.buses.length} from the town fleet.`
        : 'Edit or pause this line to free buses for another route.'}</p>`}
      ${line.paused ? null : html`<div>${line.buses.map((b, i) => {
        const finishing = i >= line.scheduled;
        const parked = line.broken || (finishing && !b.moving && !b.load);
        const position = b.moving ? 'To stop ' + (1 + b.next) : 'At stop ' + (1 + b.at);
        return html`<button class="ui-row bus-vehicle" ?disabled=${parked} @click=${() => actions.locate(b.pos)}>
          <strong>Bus ${i + 1}</strong>
          <span>${parked ? 'Off duty' : finishing ? 'Finishing trip' : position}</span>
          <span class="bus-seats"><meter min="0" max=${line.seats} value=${b.load} aria-label="Seats occupied"></meter>
            ${b.load} / ${line.seats}</span>
        </button>`;
      })}</div>`}`;
  }

  function setConfirm(next?: typeof confirm) {
    confirm = next;
    actions.refresh();
  }

  function controls(line: Line, f: Finances) {
    const cost = quote(f, line.buses.length);
    const purchase = line.paused && cost.price > 0;
    if (line.paused && confirm === 'pause') confirm = undefined;
    const resume = confirm === 'resume';
    if (confirm) return html`
      <div class="line-confirm">
        <p>${resume ? `Resume ${line.name}? ${cost.changes} · ${cost.payment}`
          : `${confirm === 'delete' ? 'Delete' : 'Pause'} ${line.name}? ${line.paused ? '' : 'Buses return to the fleet. Riders will try driving.'}`}</p>
        <div class="ui-actions">
          <button class=${resume ? "ui-primary" : "ui-danger"} ?disabled=${resume && cost.short} @click=${() => {
            if (confirm === 'delete') actions.remove();
            else actions.pause(line);
          }}>${resume ? 'Confirm purchase' : confirm === 'delete' ? 'Confirm deletion' : 'Confirm pause'}</button>
          <button @click=${() => setConfirm()}>Cancel</button>
        </div>
      </div>`;
    return html`
      ${purchase ? html`<p class=${cost.short ? 'bus-error' : 'bus-tip'}>To resume · ${cost.changes} · ${cost.payment}</p>` : null}
      <div class="ui-actions line-tools">
        <button class="ui-danger" aria-label="Delete line" title="Delete line" @click=${() => setConfirm('delete')}>
          <svg viewBox="0 0 24 24"><path d="M4 6h16M9 6V3h6v3m-9 0 1 15h10l1-15M10 10v7m4-7v7"/></svg>
        </button>
        <button aria-label="Copy line" title="Copy line" @click=${() => actions.edit(line, true)}>
          <svg viewBox="0 0 24 24"><rect x="8" y="8" width="13" height="13" rx="2"/><path d="M15 5V3H3v12h2"/></svg>
        </button>
        <button ?disabled=${purchase && cost.short}
          @click=${() => line.paused && !purchase ? actions.pause(line) : setConfirm(line.paused ? 'resume' : 'pause')}>${line.paused ? 'Resume line' : 'Pause line'}</button>
        <button class="ui-primary" @click=${() => actions.edit(line)}>Edit line</button>
      </div>`;
  }

  function render(lines: Line[], line: Line, plan: Plan, stations: Map<string, Station>, f: Finances) {
    return html`
      ${list(lines, line)}
      <div class="ui-row line-summary">
        <div>
          <strong title=${line.name}>${line.name}</strong>
          <span>${line.stops.length} stops · ${line.paused ? 'Paused' : plan.problem ? 'No route'
            : !line.scheduled ? 'Off until ' + resumes(line.periods, line.hour) : '≈ every ' + duration(gap(plan.seconds, line.scheduled, line.interval))}</span>
        </div>
        ${lines.length > 1 ? html`
          <button class="ui-icon" aria-pressed=${solo} aria-label="Show only selected line"
            title="Show only selected line" @click=${() => { solo = !solo; actions.refresh(); }}>
            <svg viewBox="0 0 24 24"><path d="M2 12Q12 -3 22 12Q12 27 2 12Z"/><circle cx="12" cy="12" r="3"/></svg>
          </button>` : null}
        <button class="ui-icon" aria-label="Show on map" title="Show on map" @click=${actions.fit}>
          <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="7"/><path d="M12 2v5m0 10v5M2 12h5m10 0h5"/><circle cx="12" cy="12" r="1"/></svg>
        </button>
      </div>
      ${plan.problem ? html`<p class="bus-error">Service suspended. ${plan.problem}</p>` : null}
      <div class="ui-metrics">
        <span><b>${aboard(line)}</b>On board</span>
        <span><b>${waiting(line)}</b>Waiting</span>
        <span><b>${line.completed}</b>Completed</span>
      </div>
      <div class="ui-segments" role="group" aria-label="Line details">
        ${(['Fleet', 'Stops', 'Performance'] as const).map(item => html`
          <button aria-pressed=${section === item} aria-haspopup=${item === 'Performance' ? 'dialog' : 'false'}
            @click=${() => {
              section = item;
              actions.showDetails();
              if (item === 'Performance') actions.showPerformance();
            }}>${item}</button>`)}
      </div>
      ${line.unfunded ? html`<p class="bus-error">Service paused when funds ran out. Resume when ready.</p>` : null}
      ${detail(lines, line, plan, stations, f)}
      ${controls(line, f)}`;
  }

  return {
    render, header, get solo() { return solo; },
    reset() { confirm = undefined; destination = 0; },
    back() {
      if (!confirm) return false;
      setConfirm();
      return true;
    },
  };
}
