import { html, render } from 'lit-html';
import { dollars, result, signed, type Finances, type Ledger } from '../transit/finance';

export function accounts(panel: HTMLElement, f: Finances, earned: number) {
  const row = (label: string, value: (day: Ledger) => number) => html`
    <tr><th>${label}</th><td>${dollars(value(f.today))}</td><td>${f.last ? dollars(value(f.last)) : '—'}</td></tr>`;
  const income = (day: Ledger) => day.deliveries + day.letters + day.grants + result(day) - day.purchases - day.roads;
  render(html`
    <summary>Town accounts</summary>
    <table>
      <thead><tr><th>Activity</th><th>Today</th><th>Yesterday</th></tr></thead>
      <tbody>
        <tr class="net"><th>Net change</th><td>${signed(income(f.today))}</td><td>${f.last ? signed(income(f.last) + earned) : '—'}</td></tr>
        <tr><th>Midnight pay</th><td>Pending</td><td>${f.last ? dollars(earned) : '—'}</td></tr>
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
