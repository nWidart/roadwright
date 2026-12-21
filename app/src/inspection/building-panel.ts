// The building panel: what the player sees of a building they click. How
// satisfied it is, as the mission card counts it, what it needs and what
// would fix that, and the people who live or work there. A person in the
// list opens in the inspector, which can go back to the building.

import { html, nothing } from 'lit-html';
import { renderPanel } from '../panel';
import { guard } from 'lit-html/directives/guard.js';
import { repeat } from 'lit-html/directives/repeat.js';
import type { Site } from '../map/demand-survey';
import { capital } from '../dom';
import { svgElement } from '../icons';
import { searchIcon } from '../progress/mission';
import { growth_slows_at, growth_stops_at } from '../pkg/sim_wasm.js';
import type { Feeling, NeedLine, PersonLine, Report } from '../panel-types';

export type { Report } from '../panel-types';

/** How bad each feeling is, for putting those worst off first. */
const WORSE: Record<Feeling, number> = { happy: 0, 'all-right': 1, bored: 2, leaving: 3 };
const FEELING_NAMES: Record<Feeling, string> = {
  happy: 'Happy',
  'all-right': 'All right, would like to go out',
  bored: 'Bored',
  leaving: 'Bored for so long they may move out',
};
const KIND_NAMES = { home: 'Home', shop: 'Shop', office: 'Office', industry: 'Industry' };


/** The face of a feeling: a round face in a colour, outlined in ink and
 *  sitting on an ink shadow, like the cards. */
function face(feeling: Feeling): SVGSVGElement {
  const svg = svgElement('svg', { viewBox: '0 0 22 23', class: `bp-face ${feeling}`, 'aria-hidden': 'true' }) as SVGSVGElement;
  const ink = { stroke: 'currentColor', 'stroke-width': 1.5, 'stroke-linecap': 'round', fill: 'none' };
  const eye = (cx: number, cy: number) => svgElement('circle', { cx, cy, r: 1.1, fill: 'currentColor' });
  const line = (d: string) => svgElement('path', { d, ...ink });
  svg.append(
    svgElement('circle', { cx: 11, cy: 12, r: 9.5, fill: 'currentColor' }),
    svgElement('circle', { cx: 11, cy: 11, r: 9.5, class: 'skin', stroke: 'currentColor', 'stroke-width': 1.6 }),
  );
  if (feeling === 'happy') {
    svg.append(
      line('M6.6 8.9q1.1-1.3 2.2 0M13.2 8.9q1.1-1.3 2.2 0'),
      svgElement('path', { d: 'M6.6 12.2q4.4 5.2 8.8 0z', fill: 'currentColor', stroke: 'currentColor', 'stroke-width': 1.3, 'stroke-linejoin': 'round' }),
      svgElement('circle', { cx: 5.4, cy: 12.4, r: 1.2, class: 'cheek' }),
      svgElement('circle', { cx: 16.6, cy: 12.4, r: 1.2, class: 'cheek' }),
    );
  } else if (feeling === 'all-right') {
    svg.append(eye(7.8, 9), eye(14.2, 9), line('M7.4 13.4q3.6 2.4 7.2 0'));
  } else if (feeling === 'bored') {
    svg.append(line('M6.4 9.2h2.8M12.8 9.2h2.8M7.8 14.2h6.4'));
  } else {
    // Worried: brows up in the middle, and a frown.
    svg.append(line('M6.2 8.2l2.6-1.1M15.8 8.2l-2.6-1.1'), eye(7.9, 10.2), eye(14.1, 10.2), line('M7.4 15.2q3.6-2.8 7.2 0'));
  }
  return svg;
}

/** How many times as long as on empty roads, written short. */
const times = (ratio: number) => `${ratio.toFixed(1)}×`;

/** How a drive of `ratio` times as long as on empty roads looks: quick
 *  while it does not slow the town's growth, bad once it stops it. */
function driveClass(ratio: number | null): string {
  if (ratio === null) return 'none';
  return ratio < growth_slows_at() ? 'quick' : ratio < growth_stops_at() ? 'slow' : 'bad';
}

export interface PanelCallbacks {
  generated: () => boolean;
  emissions: (at: Report['at']) => string | undefined;
  demand: (at: Report['at']) => Site | undefined;
  /** Moves the map to a point. */
  goTo: (x: number, y: number) => void;
  /** Opens a person of the list in the inspector. */
  pick: (id: string) => void;
  move: (report: Report) => void;
  demolish: (report: Report) => void;
  close: () => void;
}

export class BuildingPanel {
  /** The person whose row the pointer or the keyboard is on, to light up on
   *  the map. */
  hovered: string | null = null;
  /** The building shown, as it was last refreshed. Null when the panel is
   *  put away. */
  report: Report | null = null;
  /** The building the panel was last opened on. Opened on it again, as
   *  when going back to it from one of its people, the panel shows the
   *  same tab and rows. */
  private shownId = '';
  private tab: 'needs' | 'people' = 'needs';
  /** The order of the people's rows: those worst off first, as they were
   *  when the panel opened, so that rows do not move under the pointer. */
  private order: string[] = [];
  constructor(
    private root: HTMLElement,
    private icon: (model: number) => string,
    private callbacks: PanelCallbacks,
  ) {
    root.setAttribute('aria-labelledby', 'building-name');
  }

  show(report: Report) {
    if (report.id !== this.shownId) {
      this.shownId = report.id;
      this.order = [];
      this.tab = 'needs';
      this.hover(null);
    }
    this.report = report;
    this.root.hidden = false;
    this.draw(report);
  }

  hide() {
    this.root.hidden = true;
    this.report = null;
    this.hover(null);
  }

  focusTab(people: boolean) {
    this.showTab(people ? 'people' : 'needs');
    this.root.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus();
  }

  private showTab(tab: 'needs' | 'people') {
    this.tab = tab;
    if (tab === 'needs') this.hover(null);
    if (this.report) this.draw(this.report);
  }

  private draw(report: Report) {
    const demand = this.callbacks.demand(report.at);
    const home = report.kind === 'home';
    const emissions = !home && this.callbacks.emissions(report.at);
    const needs = this.tab === 'needs';
    const held = home ? 'living here' : 'workers';
    let summary = `${report.taken} of ${report.places} ${held}`;
    if (report.shop_staff != null) {
      summary = `${report.taken} of ${report.places} jobs filled · ${report.shop_staff} on site`;
    } else {
      summary += report.shoppers > 0
        ? ` · ${report.shopping} of ${report.shoppers} here now`
        : ` · ${report.shopping} here now`;
    }
    const supplied = report.supplied;
    const takes = report.takes.length ? `Takes ${report.takes.join(' or ').toLowerCase()}` : '';
    const makes = report.makes ? `makes ${report.makes.toLowerCase()}` : '';
    const flow = [takes, makes].filter(Boolean).join(', ');
    const people = this.orderedPeople(report.people);
    renderPanel(this.root, html`
      <div class="bp-head">
        <img class="bp-pic" alt="" src=${this.icon(report.model) ?? ''}>
        <div class="bp-title">
          <h2 id="building-name">${report.name}</h2>
          <div class="bp-line">
            <span class="bp-kind" data-kind=${report.kind}>${KIND_NAMES[report.kind]}</span>
            <span class="bp-summary">${summary}</span>
          </div>
        </div>
        <div class="bp-actions">
          <button type="button" class="ui-icon" aria-label="Demolish this building" title="Demolish this building"
            @click=${() => this.callbacks.demolish(report)}>
            <svg width="19" height="19" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>
            </svg>
          </button>
          <button type="button" class="bp-move ui-icon" aria-label="Move this building" title="Move this building"
            @click=${() => this.callbacks.move(report)}>
            <svg width="19" height="19" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 2v20M2 12h20M8.5 5.5 12 2l3.5 3.5M8.5 18.5 12 22l3.5-3.5M5.5 8.5 2 12l3.5 3.5M18.5 8.5 22 12l-3.5 3.5"/>
            </svg>
          </button>
          <button type="button" class="bp-close ui-icon" aria-label="Close" @click=${this.callbacks.close}>×</button>
        </div>
      </div>
      ${demand ? html`<div class="bp-demand">
        <b>Estimated bus reach</b>
        <div>No link ${demand.access[0]} · 1 change ${demand.access[1]} · Direct ${demand.access[2]}</div>
        <b>Commuting now</b>
        <div>${demand.live[0]} walking · ${demand.live[1]} driving · ${demand.live[2]} on bus</div>
      </div>` : nothing}
      ${this.score(report)}
      <button-group class="bp-tabs" role="tablist" aria-label="Building details">
        <button type="button" class="bp-tab" role="tab" aria-controls="bp-needs"
          tabindex=${needs ? 0 : -1} aria-selected=${needs} @click=${() => this.showTab('needs')}>Needs</button>
        <button type="button" class="bp-tab" role="tab" aria-controls="bp-people"
          tabindex=${needs ? -1 : 0} aria-selected=${!needs} @click=${() => this.showTab('people')}>${home ? 'Residents' : 'Workers'} ${people.length}</button>
      </button-group>
      <div class="bp-part" id="bp-needs" role="tabpanel" ?hidden=${!needs}>
        <div class="bp-flow" ?hidden=${!flow}>
          ${supplied ? html`
            ${supplied.length} of ${report.takes.length} products supplied
            <div class="bp-products">${report.takes.map(product => {
              const here = supplied.includes(product);
              return html`<span class=${here ? 'supplied' : 'waiting'}>
                ${here ? '✓' : '…'} ${product}
              </span>`;
            })}</div>
          ` : flow ? capital(flow) + '.' : ''}
          ${report.shop_staff != null ? html`<div class="bp-stock">
            ${report.shopping} shopping · ${report.shopping >= report.shoppers ? 'Full' : `${report.shoppers - report.shopping} free`}
            <div>Current capacity with ${report.shop_staff} on site is ${report.shoppers} shoppers.</div>
            <div>Local shoppers can visit between shifts. Staff on site increase capacity.</div>
          </div>` : nothing}
          ${report.stock ? html`<div class="bp-stock">${report.stock}</div>` : nothing}
        </div>
        ${emissions ? html`<div class="bp-flow">Emissions now · ${emissions}</div>` : nothing}
        <ul class="bp-needs">${repeat(report.needs, need => need.title, need => this.need(need))}</ul>
      </div>
      <div class="bp-part" id="bp-people" role="tabpanel" ?hidden=${needs}>
        ${this.stats(report)}
        <ul class="bp-people" @pointerleave=${() => this.hover(null)}>${repeat(
          people, person => person.id, person => this.person(person),
        )}</ul>
        <p class="bp-empty" ?hidden=${people.length > 0}>${home ? 'Nobody lives here yet.' : 'Nobody works here yet.'}</p>
      </div>
    `);
  }

  private score(report: Report) {
    const percent = Math.round(report.satisfaction * 100);
    const mood = percent >= 80 ? 'good' : percent >= 60 ? 'fair' : 'bad';
    const worst = report.needs.find(n => n.cost >= 0.005);
    const pending = report.needs.some(n => n.state === 'pending');
    const provisional = pending || !report.has_trip;
    const verdict = !worst && provisional ? 'Waiting for trips'
      : { good: 'Satisfied', fair: 'Fairly satisfied', bad: 'Unhappy' }[mood];
    const unmeasured = this.callbacks.generated() ? 'No measured commute yet.' : 'No measured drive to work yet.';
    const waiting = pending ? unmeasured : !report.has_trip ? 'No completed trip yet.' : '';
    const reason = worst ? `Largest deduction · ${worst.title.toLowerCase()} (−${points(worst.cost)} points). ${waiting}`
      : waiting || 'It has all it needs.';
    return html`<div class="bp-score" data-mood=${provisional ? 'pending' : mood}>
      <div class="bp-ring" style="--part: ${percent}"><b>${percent}</b></div>
      <div><div class="bp-label">Building satisfaction${provisional ? ' · Provisional' : ''}</div>
        <div class="bp-verdict">${verdict}</div><div class="bp-reason">${reason}</div></div>
    </div>`;
  }

  private need({ state, title, why, focus, fix, cost }: NeedLine) {
    const dot = { pending: '…', met: '✓', half: '~', unmet: '!' }[state];
    const look = focus ? html` <button type="button" class="bp-look" aria-label="Show where: ${title}"
      data-need=${title} @click=${() => this.callbacks.goTo(...focus)}>${searchIcon}show</button>` : nothing;
    return html`<li class="bp-need ${state}">
      <span class="bp-dot" aria-hidden="true">${dot}</span>
      <div>
        <div class="bp-need-title">${title}</div>
        <div class="bp-why">${why}${look}</div>
        ${fix ? html`<div class="bp-fix">${fix}</div>` : nothing}
      </div>
      <span class="bp-cost">${state === 'pending' ? '—' : state === 'met' ? 'ok' : `−${points(cost)}`}</span>
    </li>`;
  }

  private stats(report: Report) {
    const home = report.kind === 'home';
    const people = report.people;
    const drives = people.flatMap((person) => (person.drive === null ? [] : [person.drive]));
    const mean = drives.length > 0 ? drives.reduce((a, b) => a + b, 0) / drives.length : null;
    const tiles: [string, string][] = [
      home
        ? [`${people.filter((p) => p.works).length} / ${people.length}`, 'have a job']
        : [`${report.taken} / ${report.places}`, 'jobs filled'],
      [mean === null ? '—' : times(mean), this.callbacks.generated() ? 'commute' : 'drive to work'],
      home
        ? [String(people.filter((p) => p.driving).length), 'on the road']
        : [String(people.filter((p) => p.here).length), 'at work now'],
    ];
    return html`<div class="ui-metrics">${tiles.map(([value, label]) =>
      html`<span><b>${value}</b>${label}</span>`)}</div>`;
  }

  private orderedPeople(people: PersonLine[]) {
    const byId = new Map(people.map((person) => [person.id, person]));
    const shown = new Set(this.order);
    const fresh = people
      .filter((person) => !shown.has(person.id))
      .sort((a, b) => WORSE[b.feeling] - WORSE[a.feeling] || Number(b.stuck) - Number(a.stuck) || (b.drive ?? 0) - (a.drive ?? 0));
    this.order = [...this.order.filter((id) => byId.has(id)), ...fresh.map((person) => person.id)];
    if (this.hovered && !byId.has(this.hovered)) this.hover(null);
    return this.order.map(id => byId.get(id)!);
  }

  private person(person: PersonLine) {
    const { id, name, feeling, drive } = person;
    const generated = this.callbacks.generated();
    const drives = drive === null ? '' : generated
      ? ` Commute: ${times(drive)} the reference time.`
      : ` Drive to work: ${times(drive)} as long as on empty roads.`;
    const title = generated ? (drives.trim() || 'No measured commute yet')
      : drive === null ? 'Has not driven to work yet' : 'Drive to work, as times as long as on empty roads';
    const label = `${name}. ${FEELING_NAMES[feeling]}. ${person.doing}${drives}`;
    const light = (event: Event) => this.hover(id, (event.currentTarget as HTMLElement).closest('li'));
    return html`<li class="bp-person" @pointerenter=${light}>
      <button type="button" class="bp-open" aria-label=${label} @click=${() => this.callbacks.pick(id)}
        @focus=${light} @blur=${() => this.hover(null)}>
        <span class="bp-initial" data-letter=${name.charCodeAt(0) % 5}>${name[0]}</span>
        <span class="bp-who">
          <span class="bp-name"><span>${name}</span>${person.letter ? html`<span class="bp-letter">letter</span>` : nothing}</span>
          <span class="bp-doing${person.stuck ? ' stuck' : ''}">${person.doing}</span>
        </span>
        <span class="bp-drive ${driveClass(drive)}"
          title=${title}>
          ${drive === null ? '—' : times(drive)}
        </span>
        ${guard([feeling], () => face(feeling))}
      </button>
    </li>`;
  }

  private hover(id: string | null, row?: Element | null) {
    if (this.hovered === id) return;
    this.root.querySelector('.bp-person.lit')?.classList.remove('lit');
    this.hovered = id;
    row?.classList.add('lit');
  }
}

/** A share of satisfaction as whole points out of 100. */
function points(cost: number): number {
  return Math.round(cost * 100);
}
