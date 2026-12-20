import { html } from 'lit-html';
import type { Area, Report } from './area-map';

export const markets = ['Local shops', 'Food market', 'Craft market', 'Tool market'];

export interface Settlement {
  id: number;
  residents: number;
  industry: number;
  filled: number;
  open: number;
  idea: { target: number; text: string } | null;
}

export function regionalReport(report: Report, selected: Area, choose: (area: Area) => void) {
  const towns = new Map(report.areas.map(a => [a.id, a]));
  const idea = report.region.find(row => row.id === selected.id)?.idea;
  const target = idea && towns.get(idea.target);
  return html`<div class="region" role="group" aria-label="Regional report">
    <h3>Regional report</h3>
    ${idea && target ? html`<p>${idea.text}</p>
      <button class="region-link" @click=${() => choose(target)}>Show ${target.name}</button>` : null}
    <div class="region-towns">
      ${report.region.map(row => {
        const town = towns.get(row.id)!;
        return html`<button aria-pressed=${selected.id === row.id} @click=${() => choose(town)}>
          <strong>${town.name}</strong> · ${row.residents} residents<br>
          ${markets[town.market]}${town.market ? ' · ' + row.open + ' open' : ''}
          ${row.industry ? html`<br>Industry jobs filled · ${row.filled} / ${row.industry}` : null}
        </button>`;
      })}
    </div>
    ${!report.plan && report.region.length === 1 ? html`<p>Name another settlement to compare jobs and visits. Borders do not build homes or create jobs.</p>` : null}
  </div>`;
}
