import { html } from 'lit-html';
import { live as liveValue } from 'lit-html/directives/live.js';
import { find } from '../dom';
import { BUILDABLE } from '../theme';
import { stopModel } from './stop-model';
import { renderPanel } from '../panel';
import type { ToolContext } from '../tools/context';
import { colourOf, duration, ink, lineManager, palette } from './manager';
import { dollars, finances, quote } from './finance';
import { busPerformance } from './performance';
import { stationIndex, stopEditor } from './stops';
import { busMap, nearRoute, type Line, type Plan, type Station, type Stop } from './map';

interface Draft {
  id: number;
  name: string;
  colour: number;
  insert?: number;
  history: Stop[][];
  stops: Stop[];
  fleet: number;
  interval: number;
}

const points = (stops: Stop[]) => new Float32Array(stops.flat());
const intervals = [5, 10, 20, 40];
const reachText = (n: number) => n + (n === 1 ? ' commuter' : ' commuters') + ' in reach';

// A line can offer a new way to work without reaching any new households.
function coverageChange(plan: Plan, editing: boolean) {
  const change = [];
  if (plan.gained) change.push(plan.gained + (plan.gained === 1 ? ' gains' : ' gain') + ' access');
  if (plan.lost) change.push(plan.lost + (plan.lost === 1 ? ' loses' : ' lose') + ' access');
  if (change.length) return change.join(' · ');
  const total = plan.demand + plan.connections;
  if (!total) return 'Connect homes to jobs or a shared stop';
  if (editing) return 'Coverage unchanged';
  return total === 1 ? 'Already has access' : `All ${total} already have access`;
}

export function setupBuses(context: ToolContext, close: () => void, changed: () => void) {
  const { sim, scene, view, report } = context;
  const panel = find('#bus-panel');
  const overlay = busMap(scene.map);
  let lines: Line[] = [];
  let selected = 0;
  let draft: Draft | undefined;
  let managingStops = false;
  let stations = new Map<string, Station>();
  const stopPanel = stopEditor(context, {
    refresh() {
      refresh();
      panel.scrollTop = 0;
      const row = panel.querySelector<HTMLElement>('.station-pick[aria-pressed=true]');
      if (row) row.parentElement!.scrollTop = row.offsetTop;
    },
    changed, done: () => toggleStops(false),
    start(pos) {
      toggleStops(false);
      if (!draft) edit();
      if (draft && pos) addStop(draft, pos);
    },
  });
  let plan: Plan;
  const routes = new Map<number, Stop[][]>();
  const stats = busPerformance(sim, (id, stop) => {
    // Find stop returns to the map even when opened through Town statistics.
    find<HTMLDialogElement>('#statistics').close();
    if (!panel.hidden && !draft && !managingStops && id !== selected) open(id);
    view.centreOn(...stop);
  });
  const showPerformance = (id = selected) => stats.show(id);
  const manager = lineManager({
    showPerformance,
    open, edit, remove, pause, refresh, locate: point => view.centreOn(...point),
    move(from, to) {
      if (!sim.move_bus(from, to)) {
        refresh();
        return report('The bus must be empty and both lines active.', 'refused');
      }
      changed();
      refresh();
      report('Bus moved to line ' + to + '.', 'choose');
    },
    showDetails() {
      refresh();
      if (panel.scrollHeight > panel.clientHeight) {
        panel.querySelector('.line-summary')?.scrollIntoView({ block: 'start' });
      }
    },
    fit() {
      const line = lines.find(l => l.id === selected);
      if (line) view.showBusLine([...line.stops, ...plan.paths.flat()]);
    },
  });
  let error = '';
  let lastCheck = 0;
  let roads = -1;
  let hoverTimer = 0;

  function toggleStops(on: boolean) {
    managingStops = on;
    manager.reset();
    hover(null);
    panel.scrollTop = 0;
    refresh(true);
  }

  function inspectStop(id: number) {
    if (!managingStops) toggleStops(true);
    stopPanel.select(id);
    // The panel can open over the shelter, especially on a phone.
    const box = scene.shelters.screenBounds(id);
    const card = panel.getBoundingClientRect();
    if (box && box.maxX > card.left && box.minX < card.right && box.maxY > card.top && box.minY < card.bottom) {
      view.centreOn(...view.toMap({ x: (box.minX + box.maxX) / 2, y: (box.minY + box.maxY) / 2 }));
    }
  }

  function open(id = 0) {
    managingStops = false;
    selected = id;
    draft = undefined;
    manager.reset();
    error = '';
    panel.scrollTop = 0;
    refresh(true);
    panel.querySelector('.line-pick[aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
  }

  function activate(on: boolean) {
    if (on === !panel.hidden) return;
    window.clearTimeout(hoverTimer);
    panel.hidden = !on;
    overlay.layer.visible = on;
    overlay.hover(null, 0);
    if (on) {
      routes.clear();
      open(selected);
    }
  }

  function edit(line?: Line, copy = false) {
    const next = 1 + lines.reduce((last, l) => Math.max(last, l.id), 0);
    const used = new Set(lines.map(colourOf));
    const free = palette.findIndex((_, i) => !used.has(i));
    draft = {
      id: copy ? 0 : line?.id ?? 0,
      name: copy && line ? `Copy of ${line.name}`.slice(0, 32) : line?.name ?? `Line ${next}`,
      colour: line && !copy ? colourOf(line) : free < 0 ? (next - 1) % palette.length : free,
      stops: line?.stops.slice() ?? [], history: [],
      fleet: line?.buses.length ?? (sim.free_build() ? 3 : 2), interval: line?.interval ?? 10,
    };
    error = '';
    panel.scrollTop = 0;
    manager.reset();
    refresh(true);
  }

  // A label change alone must never re-snap stops or displace passengers.
  function serviceChanged(d: Draft) {
    const line = lines.find(l => l.id === d.id);
    return !line || d.fleet !== line.buses.length || d.interval !== line.interval
      || d.stops.length !== line.stops.length
      || d.stops.some(([x, y], i) => x !== line.stops[i][0] || y !== line.stops[i][1]);
  }

  function save() {
    const d = draft;
    if (!d) return;
    try {
      if (serviceChanged(d)) {
        selected = sim.set_bus_line(d.id, points(d.stops), d.fleet, d.interval);
      }
    } catch (e) {
      return refuse((e as Error).message);
    }
    sim.label_bus_line(selected, d.name, d.colour);
    routes.delete(selected);
    changed();
    open(selected);
    report(`Line ${selected} saved.`, 'choose');
  }

  function pause(line: Line) {
    if (!sim.pause_bus_line(line.id, !line.paused)) {
      refresh();
      return report('Check available buses and funds before resuming.', 'refused');
    }
    changed();
    manager.reset();
    refresh();
    report(`${line.name} ${line.paused ? 'resumed' : 'paused'}.`, 'choose');
  }

  function remove() {
    routes.delete(selected);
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

  // Target the marker before the road, including on curves and at junctions.
  function nearest(point: Stop) {
    const shelter = scene.shelters.at(...point);
    if (shelter) return stations.get(shelter.pos.toString());
    let best: Station | undefined;
    let distance = Math.min(20, 14 / scene.map.scale.x);
    for (const stop of stations.values()) {
      const d = Math.hypot(point[0] - stop.pos[0], point[1] - stop.pos[1]);
      if (d < distance) {
        best = stop;
        distance = d;
      }
    }
    return best;
  }

  function snap(point: Stop): Stop | null {
    const [x, y] = sim.bus_stop(...point, context.reach());
    return x === undefined ? null : [x, y];
  }

  function withStop(d: Draft, pos: Stop) {
    const next = d.stops.slice();
    next.splice(d.insert ?? next.length, 0, pos);
    return next;
  }

  function hover(point: Stop | null) {
    window.clearTimeout(hoverTimer);
    context.showChips([]);
    const station = point && nearest(point);
    const pos = (managingStops || draft) && point ? station?.pos ?? snap(point) : null;
    const duplicate = pos && draft?.stops.some(([x, y]) => Math.hypot(pos[0] - x, pos[1] - y) < 12 / scene.map.scale.x);
    if (scene.ghost) {
      scene.ghost.visible = false;
      if (view.projection.tilted && pos && !station && !duplicate) {
        const [x, y, u, v] = sim.shelter_preview(...pos);
        if (x !== undefined) scene.ghost.showPlot('bus-stop', x, y, Math.atan2(v, u), BUILDABLE,
          (_, faces) => stopModel(faces, { kerb: [0, 0], along: [1, 0] }));
      }
    }
    if (station && (managingStops ? station.id !== stopPanel.selected : draft || !manager.solo)) {
      context.showChips([station.name, ...station.lines.map(l => l.name), station.waiting + ' waiting']);
    }
    if (managingStops) return overlay.hover(station ? null : pos, plan.reach);
    if (!draft || !pos || duplicate) {
      return overlay.hover(null, 0);
    }
    overlay.hover(pos, plan.reach);
    // Wait until the pointer settles before routing a second round trip.
    hoverTimer = window.setTimeout(() => {
      if (!draft || panel.hidden) return;
      const preview: Plan = JSON.parse(sim.bus_plan(points(withStop(draft, pos)), draft.id));
      if (preview.problem) return context.showChips([preview.problem], true);
      const i = draft.insert ?? draft.stops.length;
      const info = [`${preview.residents[i]} residents · ${preview.jobs[i]} jobs`];
      if (station) info.unshift('Use ' + station.name);
      if (draft.stops.length) {
        info.push(reachText(preview.demand + preview.connections));
        if (preview.gained || preview.lost) info.push(coverageChange(preview, !!draft.id));
      }
      context.showChips(info);
    }, 100);
  }

  function click(point: Stop) {
    if (managingStops) {
      const station = nearest(point);
      if (station) return inspectStop(station.id);
      const pos = snap(point);
      if (pos) stopPanel.place(pos);
      else refuse('Click a street at ground level.');
      return;
    }
    if (!draft) {
      const shelter = scene.shelters.at(...point);
      if (shelter) return inspectStop(shelter.id);
      if (manager.solo) return;
      const matches = lines.filter(l => {
        const path = routes.get(l.id);
        return l.stops.some(([x, y]) => Math.hypot(x - point[0], y - point[1]) < context.reach())
          || path && nearRoute(point, path, context.reach());
      });
      // Repeated clicks cycle through lines sharing a street.
      if (matches.length) open(matches[(matches.findIndex(l => l.id === selected) + 1) % matches.length].id);
      return;
    }
    const stop = nearest(point)?.pos ?? snap(point);
    if (!stop) return refuse('Click a street at ground level.');
    addStop(draft, stop);
  }

  function addStop(draft: Draft, stop: Stop) {
    const next = withStop(draft, stop);
    const preview: Plan = JSON.parse(sim.bus_plan(points(next), draft.id));
    if (preview.problem) return refuse(preview.problem);
    const number = draft.insert === undefined ? next.length : draft.insert + 1;
    updateStops(draft, next);
    report(`Stop ${number} added. ${reachText(preview.demand + preview.connections)}.`, 'choose');
  }

  function updateStops(d: Draft, next: Stop[]) {
    d.history.push(d.stops);
    d.stops = next;
    d.insert = undefined;
    error = '';
    hover(null);
    refresh(true);
  }

  function back() {
    if (managingStops) {
      toggleStops(false);
      return true;
    }
    if (manager.back()) return true;
    if (!draft) return false;
    const previous = draft.insert === undefined ? draft.history.pop() : draft.stops;
    if (previous) {
      draft.stops = previous;
      draft.insert = undefined;
      error = '';
      hover(null);
      refresh(true);
    } else if (lines.length) open(selected);
    else return false;
    return true;
  }

  function stopsList(d: Draft) {
    return html`<div class="bus-stops">${d.stops.map((stop, i) => html`
      <div class="ui-row">
        <button class="bus-stop" aria-label="Go to stop ${i + 1}" @click=${() => view.centreOn(...stop)}>
          <b>${i + 1}</b><span class="stop-caption">
            <strong>${stations.get(stop.toString())?.name ?? 'New stop'}</strong>
            ${plan.residents[i]} residents · ${plan.jobs[i]} jobs
          </span>
        </button>
        ${i < d.stops.length - 1 ? html`
          <button class="ui-icon" aria-label="Insert after stop ${i + 1}" title="Insert after stop ${i + 1}"
            aria-pressed=${d.insert === i + 1} @click=${() => {
              d.insert = d.insert === i + 1 ? undefined : i + 1;
              error = '';
              refresh();
            }}>+</button>` : null}
        <button class="ui-icon" aria-label="Remove stop ${i + 1}" title="Remove stop ${i + 1}"
          @click=${() => updateStops(d, d.stops.filter((_, n) => n !== i))}>×</button>
      </div>`)}
    </div>`;
  }

  function toggleDemand() {
    const next = scene.overlay === 'demand' ? 'none' : 'demand';
    find<HTMLInputElement>(`input[name=overlay][value="${next}"]`).click();
    refresh();
  }

  function planning(d: Draft) {
    const n = d.stops.length;
    const valid = n >= 2 && !plan.problem;
    const original = lines.find(l => l.id === d.id);
    const paused = original?.paused;
    const f = finances(sim);
    const cost = quote(f, d.fleet, paused ? 0 : original?.buses.length);
    return html`
      <input class="line-input" aria-label="Line name" maxlength="32" placeholder="Line name"
        .value=${liveValue(d.name)} @input=${(e: Event) => { d.name = (e.target as HTMLInputElement).value; }}>
      <div class="line-palette" role="group" aria-label="Line colour">
        ${palette.map(([name, colour], i) => html`
          <button aria-label=${name} title=${name} style="--swatch: ${colour}" aria-pressed=${d.colour === i}
            @click=${() => { d.colour = i; refresh(); }}>${d.colour === i ? '✓' : ''}</button>`)}
      </div>
      <p class="bus-tip">${d.insert !== undefined ? `Click a street to insert a stop after stop ${d.insert}.` : !n ? 'Click an existing stop or a street near homes.'
        : n === 1 ? 'Choose another stop or click a street near jobs.'
        : 'Click a stop to connect lines, or a street to add one.'}</p>
      ${error || plan.problem ? html`<p class="bus-error" role="alert">${error || plan.problem}</p>` : null}
      <div class="ui-row">
        <strong>Stops · ${n}</strong><span>${plan.reach} m walk</span>
        <button class="bus-demand-toggle" aria-pressed=${scene.overlay === 'demand'}
          @click=${toggleDemand}>Bus demand</button>
      </div>
      ${stopsList(d)}
      <div class="ui-row">
        <strong>Buses</strong>
        <div class="ui-stepper">
          <button aria-label="Remove bus" ?disabled=${d.fleet === 1} @click=${() => { d.fleet--; refresh(); }}>−</button>
          <b>${d.fleet}</b>
          <button aria-label="Add bus" ?disabled=${d.fleet === 6} @click=${() => { d.fleet++; refresh(); }}>+</button>
        </div>
      </div>
      ${f.free ? null : html`<p class="bus-tip">${cost.service}<br>
        ${dollars(f.fare)} fare + ${dollars(f.funding)} funding per trip</p>`}
      <strong>Minimum gap at stop 1</strong>
      <div class="ui-segments" role="group" aria-label="Minimum departure gap">
        ${intervals.map(t => html`<button aria-pressed=${d.interval === t}
          @click=${() => { d.interval = t; refresh(); }}>${duration(t)}</button>`)}
      </div>
      ${valid ? html`<span>Estimated service every ${duration(Math.max(d.interval, plan.seconds / d.fleet))}</span>` : null}
      <div class="ui-actions bus-draft-actions">
        ${valid ? html`<p class="bus-summary" data-change=${plan.lost ? 'loss' : plan.gained ? 'gain' : 'same'}
          title="Commuters with a route to work, including one change">
          <strong>${reachText(plan.demand + plan.connections)}</strong>${plan.connections ? ' · ' + plan.connections + ' via transfer' : ''}
          <span class="bus-change">${paused ? 'If resumed · ' : ''}${coverageChange(plan, !!d.id)}</span>
        </p>` : null}
        ${f.free ? null : html`<div class="fleet-quote" data-short=${!paused && cost.short}>
          ${paused ? 'Buses assigned on resume' : html`<b>${cost.changes || 'Same fleet'}</b><span>${cost.payment}</span>`}
        </div>`}
        <button @click=${() => lines.length ? open(selected) : close()}>Cancel</button>
        <button class="ui-primary" ?disabled=${(!valid && serviceChanged(d)) || (!paused && cost.short)} @click=${save}>${d.id ? 'Save changes' : 'Start line'}</button>
      </div>`;
  }

  function refresh(replan = false) {
    if (panel.hidden) return;
    lines = JSON.parse(sim.bus_lines());
    const all: Station[] = JSON.parse(sim.bus_stops());
    stations = stationIndex(all, lines);
    const live = lines.find(l => l.id === selected) ?? lines[0];
    if (!live && !draft) return edit();
    if (live) selected = live.id;
    const stops = managingStops ? [] : draft?.stops ?? live.stops;
    const now = performance.now();
    const changedRoads = roads !== sim.road_changes();
    if (changedRoads) {
      routes.clear();
      roads = sim.road_changes();
    }
    if (replan || changedRoads || now - lastCheck > 1000) {
      plan = JSON.parse(sim.bus_plan(points(stops), draft?.id ?? selected));
      if (!draft && !managingStops) routes.set(selected, plan.paths);
      lastCheck = now;
    }
    const others = managingStops ? lines : manager.solo && !draft ? []
      : lines.filter(l => l.id !== (draft?.id ?? selected));
    for (const other of others) {
      if (!routes.has(other.id)) routes.set(other.id, JSON.parse(sim.bus_paths(other.id)));
    }
    const paint = ink(draft?.colour ?? colourOf(live));
    panel.style.setProperty('--line', paint);
    const focus = managingStops ? stopPanel.current(all) : undefined;
    overlay.draw(stops, plan, paint, others, routes, stations, managingStops || draft ? undefined : live, focus);
    renderPanel(panel, html`
      <header class="ui-row">
        ${managingStops ? html`<h2>Bus stops · ${all.length}</h2>` : draft ? html`<h2>${draft.id ? 'Edit line' : 'New bus line'}</h2>` : manager.header()}
        ${managingStops && all.length > 1 ? html`<button class="open-stops"
          @click=${() => panel.querySelector('.station-list')?.scrollIntoView({ block: 'nearest' })}>Stop list</button>` : null}
        ${managingStops ? null : html`<button class="open-stops" @click=${() => toggleStops(true)}>Bus stops</button>`}
        <button class="ui-icon" aria-label="Close buses" @click=${close}>×</button>
      </header>
      ${managingStops ? stopPanel.render(all, focus, draft?.stops, !!draft?.id)
        : draft ? planning(draft) : manager.render(lines, live, plan, stations, finances(sim))}
    `);
  }
  return { activate, hover, click, refresh, back, inspectStop, showPerformance, performance: stats.dialog };
}
