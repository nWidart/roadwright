import { html, render } from 'lit-html';
import { element, find } from '../dom';
import { areaMap, areaColour, readPlan, writePlan, tools, contains, type Area, type Report } from './area-map';
import type { TownMap } from '../map/scene';
import { markets, regionalReport } from './region';
import './areas.css';

const supply = [
  'Shoppers choose nearby shops for everyday visits.',
  'Any shop with an assigned worker and a recent food delivery. Small shops also accept grain or fish.',
  'A medium or large shop with an assigned worker and a recent delivery of copper goods.',
  'A large shop with an assigned worker and a recent delivery of steel.',
];

function totals(report: Report, a: Area) {
  const plots = report.plots.filter((p) => contains(a, p.pos));
  const homes = plots.filter((p) => p.kind === 'home');
  const work = plots.filter((p) => p.kind !== 'home');
  const sum = (list: typeof plots, key: 'places' | 'taken') => list.reduce((n, p) => n + p[key], 0);
  const exposed = homes.filter((p) => p.noise > 0 || p.air > 0).length;
  return html`<div class="ui-metrics">
      <span><b>${sum(homes, 'taken')}</b>Residents</span>
      <span><b>${sum(work, 'taken')} / ${sum(work, 'places')}</b>Jobs filled</span>
      <span><b>${work.filter((p) => p.kind === 'shop').length}</b>Shops</span>
    </div>
    ${homes.length ? html`<p>${exposed} of ${homes.length} residential buildings exposed to noise or air pollution from nearby businesses.</p>` : null}`;
}

function connections(report: Report, a: Area) {
  const others = report.areas.filter((other) => other.parent === 0 && other.id !== (a.parent || a.id));
  const rows = new Map<number, { name: string; values: number[] }>();
  function count(pairs: Report['commutes'], index: number) {
    for (const [home, dest] of pairs) {
      const out = contains(a, home);
      if (out === contains(a, dest)) continue;
      const p = out ? dest : home;
      const town = others.find((other) => contains(other, p));
      const local = a.parent && report.areas.some((parent) => parent.id === a.parent && contains(parent, p));
      const key = town?.id ?? (local ? -1 : 0);
      const row = rows.get(key) ?? {
        name: town?.name ?? (local ? 'Rest of town' : 'Unassigned'),
        values: Array(report.arrivals ? 6 : 4).fill(0),
      };
      row.values[index + Number(out)]++;
      rows.set(key, row);
    }
  }
  count(report.commutes, 0);
  if (report.arrivals) count(report.arrivals, 2);
  count(report.visits, report.arrivals ? 4 : 2);
  const localVisits = (pairs: Report['visits']) => pairs.filter(([, shop]) => contains(a, shop)).length;
  return html`<h3>Across the border</h3>
    ${
      rows.size
        ? html`<table>
            <thead>
              <tr>
                <th></th>
                <th colspan="2">${report.arrivals ? 'Jobs' : 'Workers'}</th>
                ${report.arrivals ? html`<th colspan="2">Arrivals</th>` : null}
                <th colspan="2">Visits</th>
              </tr>
              <tr>
                <th>Area</th>
                ${report.arrivals ? html`<th>In</th><th>Out</th>` : null}
                <th>In</th>
                <th>Out</th>
                <th>In</th>
                <th>Out</th>
              </tr>
            </thead>
            <tbody>
              ${Array.from(
                rows,
                ([, { name, values }]) =>
                  html`<tr>
                    <th>${name}</th>
                    ${values.map((n) => html`<td>${n || '–'}</td>`)}
                  </tr>`,
              )}
            </tbody>
          </table>`
        : html`<p>No cross-border jobs or shop visits yet.</p>`
    }
    ${report.busVisits ? html`<p>Shop visits by bus · ${localVisits(report.busVisits)} of ${localVisits(report.visits)}
      admissions here in the last 24 game hours, including local shoppers.</p>` : null}
    <p>
      ${report.arrivals
        ? 'Jobs show current assignments. Arrivals count completed trips from home to work in the last 24 game hours this session.'
        : 'Workers show current job assignments.'}
      Visits count shoppers admitted in the last 24 game hours, grouped by home.
      Visits are recorded only while the map has named areas.
    </p>`;
}

interface TownPin { id: number; name: string; x: number; y: number }

function townPins({ sim, scene: { map } }: TownMap) {
  const layer = find('#town-pins');
  const towns: TownPin[] = JSON.parse(sim.town_pins());
  const pins = towns.map(town => {
    const label = element('span', { textContent: town.name });
    const pin = element('div');
    pin.style.color = areaColour(town.id);
    pin.append(label);
    return { town, pin, label, x: NaN, y: NaN };
  });
  layer.replaceChildren(...pins.map(p => p.pin));

  let width = 0, height = 0;
  return () => {
    if (!pins.length) return;
    let moved = width !== innerWidth || height !== innerHeight;
    width = innerWidth;
    height = innerHeight;
    for (const p of pins) {
      const point = map.toGlobal(p.town);
      const x = Math.round(point.x), y = Math.round(point.y);
      if (x === p.x && y === p.y) continue;
      p.x = x;
      p.y = y;
      moved = true;
    }
    if (!moved) return;
    // Keep names upright and at a readable size. Try below the pin when
    // two names would overlap, then leave just the dot until we zoom in.
    const widths = pins.map(p => p.label.offsetWidth);
    const used = pins.map(p => new DOMRect(p.x - 7, p.y - 7, 14, 14));
    pins.forEach(({ pin, label, x, y }, i) => {
      pin.style.translate = `${x}px ${y}px`;
      if (x < 0 || x > width || y < 0 || y > height) {
        label.style.visibility = 'hidden';
        return;
      }
      const left = Math.max(4, Math.min(x - widths[i] / 2, width - widths[i] - 4));
      const top = [y - 35, y + 9].find(t => t >= 0 && t + 26 <= height &&
        !used.some(r => r.left < left + widths[i] + 4 && r.right + 4 > left && r.top < t + 28 && r.bottom + 2 > t));
      label.style.visibility = top === undefined ? 'hidden' : '';
      if (top === undefined) return;
      used.push(new DOMRect(left, top, widths[i], 26));
      label.style.translate = `${left - x}px ${top - y}px`;
    });
  };
}

export function setupAreas(town: TownMap, changed: () => void, expand: () => void) {
  let placePins = townPins(town);
  const dialog = element('dialog', { className: 'stats-window', id: 'areas' });
  dialog.setAttribute('aria-labelledby', 'areas-title');
  document.body.append(dialog);
  const launch = find('#open-areas');
  launch.onclick = show;
  function show() {
    const read = (): Report => readPlan(town.sim.area_report());
    let report = read();
    const tiles = town.sim.tile_info();
    function showTiles() {
      // The area editor restores the old camera as it closes.
      dialog.addEventListener('close', expand, { once: true });
      dialog.close();
    }
    let selected = report.areas[0] as Area | undefined;
    let draft: Area | undefined;
    let removing = false;
    let error = '';
    render(
      html` <canvas tabindex="0" aria-label="Area map. Use arrows to aim and Enter to paint."></canvas>
        <div class="card ui-stepper">
          <button aria-label="Zoom out" @click=${() => map.zoom(0.75)}>−</button>
          <button aria-label="Zoom in" @click=${() => map.zoom(4 / 3)}>+</button>
          <button @click=${() => map.fit()}>Fit</button>
        </div>
        <aside class="card">
          <header class="ui-row">
            <h2 id="areas-title">Towns & districts</h2>
            <button class="ui-icon" aria-label="Close towns and districts" autofocus @click=${() => dialog.close()}>
              ×
            </button>
          </header>
          <section class="area-info"></section>
        </aside>`,
      dialog,
    );
    const info = dialog.querySelector<HTMLElement>('.area-info')!;
    const canvas = dialog.querySelector('canvas')!;
    dialog.showModal();
    const map = areaMap(
      canvas,
      town,
      () => report,
      choose,
      (hint) => {
        error = hint ?? '';
        draw();
      },
    );
    dialog.onclose = () => {
      map.close();
      render(null, dialog);
      dialog.onclose = dialog.oncancel = null;
    };
    dialog.oncancel = (e) => {
      if (draft) {
        e.preventDefault();
        choose(selected);
      }
    };

    function choose(area?: Area) {
      selected = area;
      draft = undefined;
      removing = false;
      error = '';
      map.show(area);
      info.parentElement!.scrollTop = 0;
      draw();
    }
    function edit(parent: number, existing?: Area) {
      const id = Math.max(0, ...report.areas.map((a) => a.id)) + 1;
      const kind = parent ? 'District' : 'Town';
      let number = 1;
      while (report.areas.some((a) => a.name === kind + ' ' + number)) number++;
      draft = existing
        ? { ...existing, cells: new Set(existing.cells) }
        : { id, parent, name: kind + ' ' + number, market: 0, cells: new Set() };
      map.show(draft, true);
      draw();
      canvas.focus({ preventScroll: true });
    }
    function apply() {
      if (!draft) return;
      const { id, parent } = draft;
      draft.name = draft.name.trim();
      const next = report.areas.slice();
      const index = next.findIndex((a) => a.id === id);
      if (index < 0) next.push(draft);
      else next[index] = draft;
      const kept = removing ? next.filter((a) => a.id !== id && a.parent !== id) : next;
      error = town.sim.set_areas(writePlan(kept));
      if (error) return draw();
      placePins = townPins(town);
      changed();
      report = read();
      choose(report.areas.find((a) => a.id === (removing ? parent : id)) ?? report.areas[0]);
    }
    function form(a: Area) {
      const kind = a.parent ? 'district' : 'town';
      const existing = report.areas.some((other) => other.id === a.id);
      if (removing)
        return html`<h3>Remove ${a.name}?</h3>
          <p>
            This clears the border and market${a.parent ? '' : ' and any districts inside'}. Buildings, roads and people
            stay in place.
          </p>
          <div class="area-actions">
            <button @click=${() => choose(selected)}>Cancel</button>
            <button class="ui-danger" @click=${apply}>Remove area</button>
          </div>`;
      return html`<h3>${existing ? 'Edit' : 'New'} ${kind}</h3>
        <div class="ui-segments" aria-label="Area tool">
          ${(['Paint', 'Erase', 'Pan'] as const).map(
            (tool) =>
              html`<button
                aria-pressed=${tool === (map.brush.pan ? 'Pan' : map.brush.erase ? 'Erase' : 'Paint')}
                @click=${() => {
                  map.brush.erase = tool === 'Erase';
                  map.brush.pan = tool === 'Pan';
                  canvas.style.cursor = map.brush.pan ? 'grab' : 'crosshair';
                  map.paint();
                  draw();
                }}
              >
                ${tool}
              </button>`,
          )}
        </div>
        <div class="ui-segments" aria-label="Brush size">
          ${(Object.keys(tools) as (keyof typeof tools)[]).map(
            (size) =>
              html`<button
                aria-pressed=${map.brush.size === size}
                title=${tools[size] ? tools[size] * 2 + ' m across' : 'Drag between opposite corners'}
                @click=${() => {
                  map.brush.size = size;
                  map.brush.pan = false;
                  canvas.style.cursor = 'crosshair';
                  draw();
                }}
              >
                ${size}
              </button>`,
          )}
        </div>
        <div class="ui-row">
          <span>${map.toolHint()}</span>
          <button ?disabled=${!map.canUndo()} @click=${map.undo}>Undo stroke</button>
        </div>
        <p>
          ${a.parent ? 'Paint inside ' + report.areas.find((t) => t.id === a.parent)?.name + '.' : 'Other towns and existing districts are protected.'}
          Right-drag to pan.
        </p>
        <label
          >Name<input
            maxlength="32"
            .value=${a.name}
            @input=${(e: Event) => (a.name = (e.target as HTMLInputElement).value)}
        /></label>
        <label
          >Speciality<select
            @change=${(e: Event) => {
              a.market = Number((e.target as HTMLSelectElement).value);
              draw();
            }}
          >
            ${markets.map((name, i) => html`<option value=${i} ?selected=${a.market === i}>${name}</option>`)}
          </select></label
        >
        <p>${supply[a.market]}</p>
        ${totals(report, a)} ${error ? html`<p role="alert">${error}</p>` : null}
        <div class="area-actions">
          <button @click=${() => choose(selected)}>Cancel</button>
          <button class="ui-primary" ?disabled=${!a.cells.size} @click=${apply}>Save ${kind}</button>
        </div>
        ${
          existing
            ? html`<button
                class="ui-danger"
                @click=${() => {
                  removing = true;
                  draw();
                }}
              >
                Remove
              </button>`
            : null
        }`;
    }
    function details(a: Area) {
      const shops = report.plots.filter(
        (p) =>
          p.open &&
          contains(a, p.pos) &&
          (a.parent || !report.areas.some((d) => d.parent === a.id && contains(d, p.pos))),
      ).length;
      return html`<div class="ui-row">
          <select
            aria-label="Selected area"
            @change=${(e: Event) => choose(report.areas.find((other) => other.id === Number((e.target as HTMLSelectElement).value)))}
          >
            ${report.areas
              .filter((t) => !t.parent)
              .map(
                (t) =>
                  html` <option value=${t.id} ?selected=${a.id === t.id}>${t.name}</option>
                    ${report.areas
                      .filter((d) => d.parent === t.id)
                      .map((d) => html` <option value=${d.id} ?selected=${a.id === d.id}>↳ ${d.name}</option>`)}`,
              )}
          </select>
          <button @click=${() => edit(a.parent, a)}>Edit</button>
        </div>
        ${regionalReport(report, a, (town) => {
          choose(town);
          map.fit(town);
        })}
        ${totals(report, a)}
        <h3>${markets[a.market]}${a.market ? ' · ' + shops + ' open' : ''}</h3>
        <p>${supply[a.market]} ${a.parent ? '' : 'Districts set their own speciality.'}</p>
        ${report.plots.some((p) => p.open) ? html`<p><i class="market-pin"></i> Gold dots mark open markets.</p>` : null}
        ${connections(report, a)}`;
    }
    function draw() {
      render(
        draft
          ? form(draft)
          : html` <div class="area-actions">
                <button class="ui-primary" @click=${() => edit(0)}>New town</button>
                ${selected && !selected.parent ? html`<button @click=${() => edit(selected!.id)}>New district</button>` : null}
              </div>
              ${tiles[0] ? html`<button @click=${showTiles}>Map tiles · ${tiles[5]} token${tiles[5] === 1 ? '' : 's'}</button>` : null}
              ${report.plan && !selected?.parent ? html`<h3>Plan a second town</h3><p>${report.plan}</p>
                ${report.focus ? html`<button @click=${() => map.showOpportunity(report.focus!)}>Show blue ring</button>` : null}` : null}
              ${
                selected
                  ? details(selected)
                  : html`<h3>Where do people live and work?</h3>
                      <p>
                        Choose New town and paint around buildings. Name two towns to compare residents, jobs and shop visits.
                        Add districts inside a town to give neighbourhoods their own markets.
                      </p>
                      <h3>Give people a reason to visit</h3>
                      <p>
                        Choose a different market for each town. Residents occasionally seek a speciality when there’s
                        time to get there and back. Keep the shops staffed and supplied.
                      </p>
                      <p>Borders do not build homes or create jobs. Place buildings and connect them by road. Land can stay unassigned.</p>`
              }`,
        info,
      );
    }
    choose(selected);
  }
  return { dialog, placePins: () => placePins() };
}
