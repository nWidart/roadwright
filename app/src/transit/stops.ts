import { html } from 'lit-html';
import { live } from 'lit-html/directives/live.js';
import { repeat } from 'lit-html/directives/repeat.js';
import type { ToolContext } from '../tools/context';
import type { Line, Station, Stop } from './map';
import { colourOf, ink } from './manager';

export function stationIndex(stops: Station[], lines: Line[]) {
  const index = new Map(stops.map(s => [s.pos.toString(), s]));
  for (const stop of stops) {
    stop.lines = [];
    stop.waiting = 0;
  }
  for (const line of lines) {
    line.stops.forEach((pos, i) => {
      const stop = index.get(pos.toString())!;
      stop.lines.push(line);
      stop.waiting += line.waiting[i];
    });
  }
  return index;
}

interface Actions {
  refresh(): void;
  changed(): void;
  done(): void;
  start(pos?: Stop): void;
}

export function stopEditor({sim, view, report}: ToolContext, actions: Actions) {
  let selected = 0;
  let name: string | undefined;

  function select(id: number) {
    selected = id;
    name = undefined;
    actions.refresh();
  }

  function place(pos: Stop) {
    try {
      select(sim.place_bus_stop(...pos));
      actions.changed();
      report('Bus stop placed. Click another street or start a line.', 'choose');
    } catch (e) {
      report((e as Error).message, 'refused');
    }
  }

  function rename(stop: Station) {
    if (sim.rename_bus_stop(stop.id, name ?? stop.name)) {
      actions.changed();
      select(stop.id);
    }
  }

  function remove(stop: Station) {
    if (sim.remove_bus_stop(stop.id)) {
      actions.changed();
      select(0);
    }
  }

  function render(stations: Station[], stop: Station | undefined, draft: Stop[] | undefined, existing: boolean) {
    const editing = existing || !!draft?.length;
    const inDraft = draft?.some(p => p.toString() === stop?.pos.toString());
    return html`
      <p class="bus-tip">Click a street to place a stop. Select a stop to see which lines serve it.</p>
      ${stations.length ? html`
        <div class="station-list">${repeat(stations, s => s.id, s => html`
          <button class="ui-row station-pick" aria-pressed=${stop === s}
            @click=${() => { select(s.id); view.centreOn(...s.pos); }}>
            <strong>${s.name}</strong>
            <span>${s.lines.length ? s.waiting + ' waiting' : 'Unassigned'}</span>
            ${s.lines.slice(0, 4).map(l => html`<b class="line-number" title=${l.name}
              style="--line:${ink(colourOf(l))}">${l.id}</b>`)}
            ${s.lines.length > 4 ? '+' + (s.lines.length - 4) : ''}
          </button>`)}</div>` : null}
      ${stop ? html`
        <form class="ui-row station-rename" @submit=${(e: Event) => { e.preventDefault(); rename(stop); }}>
          <input class="line-input" maxlength="32" aria-label="Stop name" .value=${live(name)}
            @input=${(e: Event) => { name = (e.target as HTMLInputElement).value; }}>
          <button>Rename</button>
        </form>
        <div class="ui-metrics">
          <span><b>${stop.lines.length}</b>Lines</span>
          <span><b>${stop.waiting}</b>Waiting</span>
          <span><b>${stop.transfers}</b>Transfers</span>
        </div>
        ${stop.lines.map(l => html`
          <div class="ui-row station-service">
            <b class="line-number" style="--line:${ink(colourOf(l))}">${l.id}</b>
            <strong>${l.name}</strong><span>${l.paused ? 'Paused' : l.broken ? 'No route' :
              l.waiting[l.stops.findIndex(p => p.toString() === stop.pos.toString())] + ' waiting'}</span>
          </div>`)}
        <div class="ui-row">
          <span>${inDraft ? 'In your current draft.' : stop.lines.length ? 'Remove from all lines first.' : 'Available for any line.'}</span>
          <button class="ui-danger" ?disabled=${inDraft || !!stop.lines.length} @click=${() => remove(stop)}>Remove stop</button>
        </div>` : null}
      <div class="ui-actions">
        <button @click=${actions.done}>Done</button>
        ${stop ? html`<button class="ui-primary" ?disabled=${inDraft} @click=${() => actions.start(stop.pos)}>${editing ? 'Add to line' : 'Start here'}</button>` : null}
        ${!editing ? html`<button @click=${() => actions.start()}>New line</button>` : null}
      </div>`;
  }

  return {
    select, place, render,
    current(stations: Station[]) {
      const stop = stations.find(s => s.id === selected) ?? stations[0];
      if (stop && (stop.id !== selected || name === undefined)) {
        selected = stop.id;
        name = stop.name;
      }
      return stop;
    },
  };
}
