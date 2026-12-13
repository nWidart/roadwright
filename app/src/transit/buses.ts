import { html } from 'lit-html';
import { find } from '../dom';
import { renderPanel } from '../panel';
import type { ToolContext } from '../tools/context';
import { busMap, type Line, type Plan, type Stop } from './map';

interface Draft {
  id: number;
  stops: Stop[];
  fleet: number;
  interval: number;
}

const points = (stops: Stop[]) => new Float32Array(stops.flat());
const intervals = [5, 10, 20, 40];
// The town clock advances six minutes per simulation second.
function duration(seconds: number) {
  const minutes = Math.round(seconds * 6);
  if (minutes < 60) return minutes + ' min';
  return Math.floor(minutes / 60) + ' h' + (minutes % 60 ? ' ' + minutes % 60 + ' min' : '');
}

const reachText = (n: number) => n + (n === 1 ? ' commuter' : ' commuters') + ' in reach';

export function setupBuses(context: ToolContext, close: () => void, changed: () => void) {
  const { sim, scene, view, report } = context;
  const panel = find('#bus-panel');
  const overlay = busMap(scene.map);
  let lines: Line[] = [];
  let selected = 0;
  let draft: Draft | undefined;
  let plan: Plan;
  let confirm = false;
  let error = '';
  let lastCheck = 0;
  let roads = -1;
  let hoverTimer = 0;

  function open(id = 0) {
    selected = id;
    draft = undefined;
    confirm = false;
    error = '';
    panel.scrollTop = 0;
    refresh(true);
  }

  function activate(on: boolean) {
    if (on === !panel.hidden) return;
    window.clearTimeout(hoverTimer);
    panel.hidden = !on;
    overlay.layer.visible = on;
    overlay.hover(null, 0);
    if (on) open(selected);
  }

  function edit(line?: Line) {
    draft = {
      id: line?.id ?? 0, stops: line?.stops.slice() ?? [],
      fleet: line?.buses.length ?? 3, interval: line?.interval ?? 10,
    };
    error = '';
    confirm = false;
    refresh(true);
  }

  function save() {
    if (!draft) return;
    try {
      selected = sim.set_bus_line(draft.id, points(draft.stops), draft.fleet, draft.interval);
    } catch (e) {
      return refuse((e as Error).message);
    }
    changed();
    open(selected);
    report(`Line ${selected} saved.`, 'choose');
  }

  function remove() {
    if (!confirm) {
      confirm = true;
      refresh();
      return;
    }
    sim.remove_bus_line(selected);
    changed();
    open();
    report('Line removed.', 'close');
  }

  function refuse(message: string) {
    error = message;
    report(message, 'refused');
    refresh();
  }

  function snap(point: Stop): Stop | null {
    const [x, y] = sim.bus_stop(...point, context.reach());
    return x === undefined ? null : [x, y];
  }

  function hover(point: Stop | null) {
    window.clearTimeout(hoverTimer);
    context.showChips([]);
    const pos = draft && point ? snap(point) : null;
    if (!draft || !pos || draft.stops.some(([x, y]) => Math.hypot(pos[0] - x, pos[1] - y) < 12 / scene.map.scale.x)) {
      return overlay.hover(null, 0);
    }
    overlay.hover(pos, plan.reach);
    // Wait until the pointer settles before routing a second round trip.
    hoverTimer = window.setTimeout(() => {
      if (!draft || panel.hidden) return;
      const preview: Plan = JSON.parse(sim.bus_plan(points([...draft.stops, pos])));
      if (preview.problem) return context.showChips([preview.problem], true);
      const i = draft.stops.length;
      const info = [`${preview.residents[i]} residents · ${preview.jobs[i]} jobs`];
      if (i) info.push(reachText(preview.demand));
      context.showChips(info);
    }, 100);
  }

  function click(point: Stop) {
    if (!draft) {
      const line = lines.find(l => l.stops.some(([x, y]) => Math.hypot(x - point[0], y - point[1]) < context.reach()));
      if (line) open(line.id);
      return;
    }
    const stop = snap(point);
    if (!stop) return refuse('Click a street at ground level.');
    const next = [...draft.stops, stop];
    const preview: Plan = JSON.parse(sim.bus_plan(points(next)));
    if (preview.problem) return refuse(preview.problem);
    draft.stops = next;
    error = '';
    hover(null);
    report(`Stop ${next.length} added. ${reachText(preview.demand)}.`, 'choose');
    refresh(true);
  }

  function drop(index: number) {
    draft!.stops.splice(index, 1);
    error = '';
    refresh(true);
  }

  function back() {
    if (confirm) {
      confirm = false;
      refresh();
    } else if (draft?.stops.length) drop(-1);
    else if (draft && lines.length) open(selected);
    else return false;
    return true;
  }

  function stopsList(stops: Stop[], line?: Line) {
    return html`<div class="bus-stops">${stops.map((stop, i) => html`
      <div class="ui-row">
        <button class="bus-stop" aria-label="Go to stop ${i + 1}" @click=${() => view.centreOn(...stop)}>
          <b>${i + 1}</b>
          ${line ? `Stop ${i + 1} · ${line.waiting[i]} waiting`
            : `${plan.residents[i]} residents · ${plan.jobs[i]} jobs`}
        </button>
        ${line ? null : html`<button class="ui-icon" aria-label="Remove stop ${i + 1}" @click=${() => drop(i)}>×</button>`}
      </div>`)}
    </div>`;
  }

  function planning(d: Draft) {
    const n = d.stops.length;
    const valid = n >= 2 && !plan.problem;
    return html`
      <p class="bus-tip">${!n ? 'Click a street near homes to place the first stop.'
        : n === 1 ? 'Now click a street near jobs. Buses return automatically.'
        : 'Add stops or start the round trip.'}</p>
      ${error || plan.problem ? html`<p class="bus-error" role="alert">${error || plan.problem}</p>` : null}
      <div class="ui-row"><strong>Stops · ${n}</strong><span>${plan.reach} m walk</span></div>
      ${stopsList(d.stops)}
      ${valid ? html`<p class="bus-summary"><strong>${reachText(plan.demand)}</strong>
        <span>Homes and jobs near different stops</span></p>` : null}
      <div class="ui-row">
        <strong>Buses</strong>
        <div class="ui-stepper">
          <button aria-label="Remove bus" ?disabled=${d.fleet === 1} @click=${() => { d.fleet--; refresh(); }}>−</button>
          <b>${d.fleet}</b>
          <button aria-label="Add bus" ?disabled=${d.fleet === 6} @click=${() => { d.fleet++; refresh(); }}>+</button>
        </div>
      </div>
      <strong>Minimum gap at stop 1</strong>
      <div class="ui-segments" role="group" aria-label="Minimum departure gap">
        ${intervals.map(t => html`<button aria-pressed=${d.interval === t}
          @click=${() => { d.interval = t; refresh(); }}>${duration(t)}</button>`)}
      </div>
      ${valid ? html`<span>Estimated service every ${duration(Math.max(d.interval, plan.seconds / d.fleet))}</span>` : null}
      <div class="ui-actions">
        <button @click=${() => lines.length ? open(selected) : close()}>Cancel</button>
        <button class="ui-primary" ?disabled=${!valid} @click=${save}>${d.id ? 'Save changes' : 'Start line'}</button>
      </div>`;
  }

  function service(line: Line) {
    const waiting = line.waiting.reduce((a, b) => a + b, 0);
    const riding = line.buses.reduce((sum, b) => sum + b.load, 0);
    return html`
      <div class="ui-row">
        <select aria-label="Bus line" @change=${(e: Event) => open(+(e.target as HTMLSelectElement).value)}>
          ${lines.map(l => html`<option value=${l.id} ?selected=${l.id === line.id}>Line ${l.id}</option>`)}
        </select>
        <button @click=${() => edit()}>+ New line</button>
      </div>
      ${plan.problem ? html`<p class="bus-error">Service suspended. ${plan.problem}</p>` : null}
      <div class="ui-metrics">
        <span><b>${riding}</b>On board</span>
        <span><b>${waiting}</b>Waiting</span>
        <span><b>${line.completed}</b>Completed</span>
      </div>
      <div class="ui-row"><strong>Fleet</strong><span>${line.seats} seats per bus</span></div>
      <div>${line.buses.map((b, i) => html`
        <button class="ui-row bus-vehicle" @click=${() => view.centreOn(...b.pos)}>
          <strong>Bus ${i + 1}</strong><span>${b.moving ? 'To' : 'At'} stop ${1 + (b.moving ? b.next : b.at)}</span>
          <strong>${b.load} / ${line.seats}</strong>
        </button>`)}
      </div>
      <div class="ui-row"><strong>Stops · ${line.stops.length}</strong><span>${line.missed} gave up waiting</span></div>
      ${stopsList(line.stops, line)}
      ${confirm ? html`<p class="bus-error">Delete Line ${line.id}? Riders will try driving.</p>` : null}
      <div class="ui-actions">
        <button class="ui-danger" @click=${remove}>${confirm ? 'Confirm deletion' : 'Delete line'}</button>
        <button class="ui-primary" @click=${() => confirm ? open(selected) : edit(line)}>${confirm ? 'Cancel' : 'Edit line'}</button>
      </div>`;
  }

  function refresh(replan = false) {
    if (panel.hidden) return;
    lines = JSON.parse(sim.bus_lines());
    const live = lines.find(l => l.id === selected) ?? lines[0];
    if (!live && !draft) return edit();
    if (live) selected = live.id;
    const stops = draft?.stops ?? live.stops;
    const now = performance.now();
    if (replan || roads !== sim.road_changes() || now - lastCheck > 1000) {
      plan = JSON.parse(sim.bus_plan(points(stops)));
      lastCheck = now;
      roads = sim.road_changes();
    }
    overlay.draw(stops, plan, draft ? undefined : live);
    renderPanel(panel, html`
      <header class="ui-row">
        <h2>${draft ? draft.id ? `Edit Line ${draft.id}` : 'New bus line' : 'Bus lines'}</h2>
        <button class="ui-icon" aria-label="Close buses" @click=${close}>×</button>
      </header>
      ${draft ? planning(draft) : service(live)}
    `);
  }
  return { activate, hover, click, refresh, back };
}
