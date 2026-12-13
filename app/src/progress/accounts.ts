import { html, render } from 'lit-html';
import { cashChange, dollars, signed, type Finances, type Ledger } from '../transit/finance';

export function accounts(panel: HTMLElement, f: Finances, earned: number) {
  const m = f.midnight;
  const midnight = (label: string, value: number) => html`
    <tr><th>${label}</th><td>Pending</td><td>${dollars(value)}</td></tr>`;
  const row = (label: string, value: (day: Ledger) => number) => html`
    <tr><th>${label}</th><td>${dollars(value(f.today))}</td><td>${f.last ? dollars(value(f.last)) : '—'}</td></tr>`;
  const payout = earned - (m?.maintenance ?? 0) + (m?.relief ?? 0);
  render(html`
    <summary>Town accounts</summary>
    <table>
      <thead><tr><th>Activity</th><th>Today</th><th>Yesterday</th></tr></thead>
      <tbody>
        <tr class="net"><th>Net change</th><td>${signed(cashChange(f.today))}</td><td>${f.last ? signed(cashChange(f.last) + payout) : '—'}</td></tr>
        ${m ? html`
          ${midnight('Grant, workers and tolls', m.base + m.workers + m.toll)}
          ${midnight('Residential tax', m.residential)}
          ${midnight('Commercial tax', m.commercial)}
          ${midnight('Road upkeep', -m.maintenance)}
          ${m.relief ? midnight('Repair relief', m.relief) : null}`
          : html`<tr><th>Midnight pay</th><td>Pending</td><td>${f.last ? dollars(earned) : '—'}</td></tr>`}
        ${row('Deliveries', d => d.deliveries)}
        ${row('Letters', d => d.letters)}
        ${row('Level rewards', d => d.grants)}
        ${row('Bus fares', d => d.fares)}
        ${row('Transit funding', d => d.funding)}
        ${row('Bus service', d => -d.costs)}
        ${row('Bus purchases', d => -d.purchases)}
        ${row('Roads, net', d => -d.roads)}
      </tbody>
    </table>
    ${f.unfunded ? html`<p class="bus-error">Service paused for lack of funds. Use the line manager to resume.</p>` : null}`, panel);
}
