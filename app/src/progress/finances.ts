import { html, render } from 'lit-html';
import { element } from '../dom';
import { cashChange, dollars, signed, type Ledger } from '../transit/finance';
import { full_rate_workers, pay_extra, pay_on_time, type Sim } from '../pkg/sim_wasm.js';
import './finances.css';

interface Assessment {
  residential: number;
  commercial: number;
  maintenance: number;
}

interface Revenue {
  base: number;
  workers: number;
  toll: number;
  assessment: Assessment;
}

interface Statement extends Revenue {
  day: number;
  free: boolean;
  activity: Ledger;
  relief: number;
  operating: number;
  net: number;
}

interface Forecast extends Revenue {
  samples: number;
  service: number;
  transit: number;
  deliveries: number;
  operating: number;
}

interface Report {
  days: Statement[];
  today: Ledger;
  forecast: Forecast;
  cash: number;
}

export const money = (n: number) => html`<strong data-negative=${n < 0}>${signed(n)}</strong>`;

function trend(days: Statement[], selected: Statement | undefined, net: boolean, select: (d: Statement) => void) {
  const values = days.map(d => net ? d.net : d.operating);
  const high = Math.max(0, ...values);
  const low = Math.min(0, ...values);
  const scale = 100 / (high - low || 1);
  const zero = high ? high * scale : low ? 0 : 50;
  return html`<div class="cash-chart" role="group" aria-label="Daily results">
    ${days.map((d, i) => {
      const v = values[i];
      return html`<button aria-pressed=${selected === d} @click=${() => select(d)}
        aria-label="Day ${d.day}, ${signed(v)}" title="Day ${d.day} · ${signed(v)}">
        <span style="--zero:${zero}%"><i data-negative=${v < 0}
          style="top:${zero - Math.max(0, v) * scale}%;height:${Math.abs(v) * scale}%"></i></span>
        ${d.day}
      </button>`;
    })}
  </div>`;
}

function row(title: string, value: number, subtotal = false) {
  return html`<div class="cash-row" data-total=${subtotal}><span>${title}</span>${money(value)}</div>`;
}

function comparison(day: Statement, previous?: Statement) {
  if (!previous || previous.free || day.free || previous.day === 1 || previous.day + 1 !== day.day) return null;
  const upkeep = day.assessment.maintenance - previous.assessment.maintenance;
  const service = day.activity.costs - previous.activity.costs;
  return html`<p>Since Day ${previous.day}, shift income changed by ${signed(day.workers - previous.workers)},
    road upkeep by ${signed(upkeep)} and bus service costs by ${signed(service)}.</p>`;
}

function statement(d: Statement, generated: boolean, missed?: number, previous?: Statement) {
  const a = d.activity;
  const rewards = a.grants + a.letters;
  return html`<div class="statement">
    <h3>Day ${d.day}${d.free ? ' · Free build at midnight' : d.day === 1 ? ' · From dawn' : ''}</h3>
    ${row('Daily grant', d.base)}
    ${row('On-time workers', d.workers)}
    ${missed === undefined ? null : html`<p>${missed
      ? dollars(missed) + ' more for perfect attendance.'
      : 'All available shift income earned.'}</p>`}
    ${row('Residential tax', d.assessment.residential)}
    ${row('Commercial tax', d.assessment.commercial)}
    ${row('Deliveries and tolls', a.deliveries + d.toll)}
    ${generated ? html`${row('Bus fares', a.fares)}${row('Transit funding', a.funding)}`
      : row('Fares and transit funding', a.fares + a.funding)}
    ${row('Bus service', -a.costs)}
    ${row('Road upkeep', -d.assessment.maintenance)}
    ${row('Operating result', d.operating, true)}
    ${generated ? comparison(d, previous) : null}
    ${generated ? html`${row('Level grants', a.grants)}${row('Letters', a.letters)}` : row('Levels and letters', rewards)}
    ${row('Roads after refunds', -a.roads)}
    ${row('Bus purchases', -a.purchases)}
    ${d.relief ? row('Repair relief', d.relief) : null}
    ${row('Cash change', d.net, true)}
  </div>`;
}

function todaySoFar(a: Ledger) {
  return html`<div class="statement">
    <h3>Today so far</h3>
    ${row('Deliveries', a.deliveries)}
    ${row('Fares and transit funding', a.fares + a.funding)}
    ${row('Bus service', -a.costs)}
    ${row('Levels and letters', a.grants + a.letters)}
    ${row('Roads after refunds', -a.roads)}
    ${row('Bus purchases', -a.purchases)}
    ${row('Cash change so far', cashChange(a), true)}
    <p>Taxes, commuter income and upkeep settle at midnight.</p>
  </div>`;
}

function outlook(f: Forecast, generated: boolean) {
  return html`<section class="outlook">
    <h3>Daily forecast</h3>
    ${row('Daily grant', f.base)}
    ${row('On-time workers', f.workers)}
    ${row('Residential tax', f.assessment.residential)}
    ${row('Commercial tax', f.assessment.commercial)}
    ${row('Deliveries and tolls', f.deliveries + f.toll)}
    ${row('Fares and transit funding', f.transit)}
    ${row('Scheduled buses', -f.service)}
    ${row('Road upkeep', -f.assessment.maintenance)}
    ${row('Operating result', f.operating, true)}
    <p>${f.samples ? 'Variable income uses ' + f.samples + (f.samples === 1 ? ' recent day.' : ' recent days.')
      : 'Variable income starts after a full day.'} Based on current taxes, roads and schedules. Excludes rewards, purchases and relief.</p>
    <h3>What changes the balance?</h3>
    ${generated ? html`<p>The first ${full_rate_workers()} on-time workers earn ${dollars(pay_on_time())} each, then ${dollars(pay_extra())} each. Compare extra shift income with daily upkeep and bus costs.</p>` : null}
    <p>Every four residents pay $1. Each filled shop job pays $1 when all its products have arrived recently.</p>
    <p>Upkeep follows construction value. The first $500 is free, the next $30,000 costs 2% daily, then 1% on the rest.</p>
    <p>A bus costs $60 per full day. Timely trips earn $6 extra. Reduce service during quiet hours to save money.</p>
  </section>`;
}

export function cityFinances(sim: Sim) {
  const dialog = element('dialog', { id: 'city-finances', className: 'card stats-window' });
  dialog.setAttribute('aria-labelledby', 'finances-title');
  dialog.setAttribute('closedby', 'any');
  document.body.append(dialog);

  function show() {
    const { cash, days, forecast, today }: Report = JSON.parse(sim.city_finances());
    const generated = sim.generated_play();
    const missed = sim.missed_pay();
    const week = cash + 7 * forecast.operating;
    // No day is selected while the statement shows today so far.
    let selected = days.at(-1);
    let net = false;
    function draw() {
      render(html`
        <header class="ui-row">
          <h2 id="finances-title">City finances</h2>
          <button class="ui-icon" autofocus aria-label="Close finances" @click=${() => dialog.close()}>×</button>
        </header>
        <div class="cash-summary">
          <div>Cash available<strong>${dollars(cash)}</strong></div>
          <div>Forecast per day${money(forecast.operating)}</div>
          <div>${week < 0 ? '7-day shortfall' : 'Cash in 7 days'}<strong data-negative=${week < 0}>${dollars(week)}</strong></div>
        </div>
        ${forecast.operating < 0 || selected?.relief ? html`<p class="cash-warning">
          ${forecast.operating < 0 ? 'Running costs exceed expected income. Review quiet bus periods and wide roads.' : ''}
          Upkeep is reduced if needed to leave $80 for repairs.</p>` : null}
        <div class="cash-grid">
          ${days.length ? html`<section>
            <div class="ui-row"><h3>History</h3>
              <div class="ui-segments" role="group" aria-label="Chart">
                <button aria-pressed=${!net} @click=${() => { net = false; draw(); }}>Operating</button>
                <button aria-pressed=${net} @click=${() => { net = true; draw(); }}>Cash change</button>
              </div>
            </div>
            <div class="cash-days">
              ${trend(days, selected, net, day => { selected = day; draw(); })}
              <button aria-pressed=${!selected} @click=${() => { selected = undefined; draw(); }}>Today</button>
            </div>
            ${selected
              ? statement(selected, generated, selected === days.at(-1) ? missed : undefined, days[days.indexOf(selected) - 1])
              : todaySoFar(today)}
          </section>` : html`<section class="first-day">
            ${todaySoFar(today)}
            <div class="cash-empty">
              <h3>First statement at midnight</h3>
              <p>Compare up to seven days of results here.</p>
            </div>
          </section>`}
          ${outlook(forecast, generated)}
        </div>`, dialog);
    }
    draw();
    dialog.showModal();
    dialog.scrollTop = 0;
  }
  return { dialog, show };
}
