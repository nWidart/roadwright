import { html, nothing, render } from 'lit-html';
import { announce, element } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import type { TileLayer } from './tiles';

type Pair = [number, number];
export interface Site {
  model: string;
  point: Pair;
  street: [Pair, Pair] | null;
}
interface Route {
  model: string;
  next: Pair;
  path: Pair[];
  site: Site;
  permit: boolean;
}
interface Advice {
  nearby: boolean[];
  sites: Site[];
  warning: Route | null;
  exchanges: Pair[];
  debt: number;
}

const label = ([x, y]: Pair) => `(${x}, ${y})`;
const tokens = (n: number) => `${n} token${n === 1 ? '' : 's'}`;

/** Survey only on request. The map can change while a player reads the card. */
export function setupLand(sim: Sim, layer: TileLayer, centreOn: (...point: Pair) => void, changed: (ok: boolean) => void) {
  const dialog = element('dialog', { className: 'card ui-menu land-survey' });
  dialog.setAttribute('aria-labelledby', 'land-title');
  document.body.append(dialog);

  function show(site: Site, locked = false) {
    layer.mark(site);
    centreOn(...site.point);
    announce(locked ? 'Unlock this tile before building.' : site.street ? 'Build a two-way street along the line, then connect it to town.' : 'Site beside an existing street.');
  }

  function inspect(tile: Pair, relief?: Route) {
    const advice: Advice | null = JSON.parse(sim.tile_preview(...tile));
    if (!advice && !relief?.permit) return;
    const { tokens: left, originX, originY, size } = layer.info();
    const warning = advice?.warning;
    const nearby = ['Water', 'Fertile land', 'Mountain'].filter((_, i) => advice?.nearby[i]);
    const revision = sim.edit_revision();
    const level = sim.city_level();
    function current() {
      dialog.close();
      if (revision === sim.edit_revision() && level === sim.city_level()) return true;
      announce('The town changed. Scout the tile again.');
      return false;
    }
    function focus([x, y]: Pair) {
      if (!current()) return;
      centreOn(originX + size * x, originY + size * y);
      layer.focus(x, y);
    }
    function take(action: () => boolean, site?: Site) {
      if (!current()) return;
      const ok = action();
      changed(ok);
      if (ok && site) show(site);
    }
    function unlock() {
      take(() => sim.unlock_tile(...tile));
      if (warning) offerRelief();
    }
    const borrowed = relief ? Math.max(0, relief.path.length - left) : 0;
    render(html`
      <header class="ui-row">
        <h2 id="land-title">Tile ${label(tile)}</h2>
        <button class="ui-icon" aria-label="Close preview" @click=${() => dialog.close()}>×</button>
      </header>
      ${relief ? html`<section class="land-warning">
        <strong>${relief.model} needs a site</strong>
        <p>${relief.permit
          ? 'No regular mine site found on this older map. Allow this mine at one dry site with street access.'
          : `Open ${relief.path.map(label).join(' and ')}. ${left ? `Spend ${tokens(left)} now. ` : ''}Repay ${tokens(borrowed)} from future levels.`}</p>
        <button class="ui-primary" @click=${() => take(() => sim.advance_land(...tile), relief.site)}>
          ${relief.permit ? 'Allow this site' : 'Take land advance'}
        </button>
      </section>` : nothing}
      ${advice ? html`
        <p><strong>Nearby terrain</strong> · ${nearby.join(' · ') || 'No resource spotted'}</p>
        <p><strong>Verified sites</strong> · ${advice.sites.length ? 'Select to locate' : 'None found'}</p>
        ${advice.sites.map(site => html`
          <button class="ui-row" @click=${() => current() && show(site, true)}>
            ${site.model} <span>${site.street ? 'needs a street' : 'existing street'}</span>
          </button>`)}
        ${warning && left ? html`<section class="land-warning">
          <strong>Keep a route to the ${warning.model.toLowerCase()}</strong>
          <p>After this purchase, your tokens may not reach a verified site.</p>
          <button class="ui-primary" @click=${() => focus(warning.next)}>Show tile ${label(warning.next)}</button>
        </section>` : nothing}
        ${advice.exchanges.length ? html`<details>
          <summary>Exchange an empty outer tile</summary>
          ${advice.exchanges.map(old => html`
            <button @click=${() => take(() => sim.exchange_tile(...old, ...tile), relief?.site)}>
              Swap ${label(old)} for ${label(tile)}
            </button>`)}
        </details>` : nothing}
        <p>${tokens(left)} available${advice.debt ? ` · ${tokens(advice.debt)} owed` : ''}</p>
        ${left ? html`<button class=${warning ? 'ui-danger' : 'ui-primary'}
          @click=${unlock}>
          ${warning ? 'Unlock anyway' : 'Unlock tile'} · 1 token
        </button>` : nothing}
      ` : nothing}
    `, dialog);
    dialog.showModal();
  }

  function offerRelief() {
    const relief: Route | null = JSON.parse(sim.land_relief());
    if (relief) inspect(relief.next, relief);
    else {
      const guide = JSON.parse(sim.land_guide()) as Site | null;
      if (guide) show(guide);
    }
  }

  return { inspect, offerRelief };
}
