// The city level card shows each goal and where to find the next problem.

import { html, nothing, type TemplateResult } from 'lit-html';
import { repeat } from 'lit-html/directives/repeat.js';
import { find } from '../dom';
import { renderPanel } from '../panel';
import { readJunctions } from '../map/lost-time';
import { unlockNames } from './unlocks';
import { penalty_label, type Sim } from '../pkg/sim_wasm.js';
import type { Journey, MissionCard as MissionCardData } from '../panel-types';

export interface MissionCallbacks {
  expand: () => void;
  previewStreet: () => string | null;
  emptyMap: () => boolean;
  models: () => Set<number>;
  road: () => void;
  place: (model: number) => void;
  reviewTraffic: () => void;
  goTo: (x: number, y: number) => void;
  building: (x: number, y: number, people?: boolean) => void;
  openUnplaced: () => void;
  showCommute: () => void;
  followWorker: (id: string) => void;
  onLevelUp: (level: number, money: number, tileTokens: number, buildingsAdded: number) => void;
}

export const searchIcon = html`<svg viewBox="0 0 20 20" aria-hidden="true">
  <circle cx="8.5" cy="8.5" r="5.5"></circle><path d="M12.8 12.8 L17 17"></path>
</svg>`;

function findButton(label: string, click: () => void) {
  return html`<button type="button" class="m-find" aria-label=${label} @click=${click}>${searchIcon}</button>`;
}

function row(done: boolean, label: string, value = '', focus?: () => void, tone = '') {
  return html`<div class="m-row">
    <span aria-hidden="true" class="m-dot${done ? ' done' : ''}">${done ? '✓' : ''}</span>
    <span class="m-label"><span class="visually-hidden">${done ? 'Complete' : 'In progress'} · </span>${label}</span>
    ${value ? html`<span class="m-val ${tone}">${value}</span>` : nothing}
    ${focus ? findButton(`Show ${label}`, focus) : nothing}
  </div>`;
}

function pct(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

export class MissionCard {
  private root = find('#mission-card');
  private links = [find('#town-goals'), find('#overlay-goals')];
  private lastTime = -1;
  private lastEdit = -1;
  private lastCard = '';
  // The town summary can wrap to two lines on a small laptop.
  private compact = matchMedia('(max-width: 980px), (max-height: 710px), (max-width: 1200px) and (max-height: 750px)');
  private collapsed = this.compact.matches;
  private rows?: TemplateResult;
  private level = 0;
  /** What the next level unlocks, by name. */
  private unlocks: string[] = [];
  private badge = '';
  private crossing = '';
  private next?: () => TemplateResult;
  private preview: string | null = '';
  private hideGuide = false;
  journey: Journey | null = null;
  private ready = false;
  blocked: [number, number] | null = null;
  goals = 0;
  goalCount = 4;
  needsBlocks = false;

  constructor(
    private sim: Sim,
    private callbacks: MissionCallbacks,
  ) {
    this.compact.addEventListener('change', () => {
      this.collapsed = this.compact.matches;
      this.draw();
    });
    this.draw();
    this.refresh();
  }

  private draw() {
    const toggle = () => {
      this.collapsed = !this.collapsed;
      this.hideGuide = this.collapsed;
      if (this.hideGuide && this.preview) this.preview = this.callbacks.previewStreet();
      this.draw();
    };
    renderPanel(this.root, html`
      <div class="m-head ui-row">
        <h2 class="m-title">City Level ${this.level}</h2>
        <span class="m-badge${this.ready ? ' ready' : ''}">${this.crossing || (this.collapsed ? `${this.goals}/${this.goalCount} goals` : this.badge)}</span>
        <button type="button" id="mission-toggle" class="ui-icon" aria-controls="mission-goals" aria-expanded=${!this.collapsed}
          aria-label=${this.collapsed ? 'Expand missions' : 'Collapse missions'} @click=${toggle}>${this.collapsed ? '+' : '−'}</button>
      </div>
      ${this.next && !this.hideGuide ? html`<div class="m-next">${this.next()}</div>` : nothing}
      <div id="mission-goals" class="m-list" ?hidden=${this.collapsed}>
        ${this.rows}
        ${this.unlocks.length ? html`<p class="m-unlocks"><strong>Level ${this.level + 1} unlocks</strong> <span>${this.unlocks.join(', ')}</span></p>` : nothing}
        ${this.sim.tile_info()[0] ? html`<button @click=${this.callbacks.expand}>Map tiles</button>` : nothing}
      </div>
    `);
  }

  private guide(data: MissionCardData) {
    const { journey, shops, challenge, waiting: [nextTrip] } = data;
    const { building, road, place, goTo, followWorker, openUnplaced } = this.callbacks;
    const action = (label: string, run: () => void) =>
      html`<button class="ui-primary" @click=${run}>${label}</button>`;
    const blocked = this.blocked;
    const broken = journey && (journey.state === 'outbound' || journey.state === 'return');
    const repair = broken ? journey.state === 'return' ? journey.job : journey.home : blocked;
    if (repair) {
      const direction = broken ? journey.state === 'return' ? ' home' : ' to work' : '';
      return html`
        ${broken ? html`<strong>${journey.name} · ${journey.workplace}</strong>` : nothing}
        ${action(`No route${direction} · Check gaps and turns`, () => building(...repair))}
      `;
    }
    const waiting = journey?.state === 'scheduled' || journey?.state === 'away';
    const junction = journey?.junction;
    const trip = journey && html`
      <strong>${journey.name} · ${journey.workplace}</strong>
      <span>${journey.state === 'arrived' ? 'Arrived at work across two blocks.'
        : journey.state === 'driving' ? 'Driving to work. Only arrivals count.'
        : journey.state === 'walking' ? 'Walking to work.'
        : journey.state === 'riding' ? 'Taking the bus to work.'
        : journey.state === 'gap' ? 'Waiting for a gap in traffic.'
        : journey.state === 'away' ? `Route open. Usual shift at ${journey.shift}.`
        : `Route open. Shift starts ${journey.shift}.`}</span>
      ${!this.collapsed ? html`<div class="m-stops">
        <button @click=${() => building(...journey.home, true)}>Home</button>
        ${junction ? html`<button @click=${() => goTo(...junction)}>Junction</button>` : nothing}
        <button @click=${() => building(...journey.job, true)}>Job</button>
      </div>` : nothing}
      <div class="m-stops">
        ${action('Follow worker', () => followWorker(journey.worker))}
        ${waiting ? html`<button @click=${() => find('input[name=speed][value="4"]').click()}>Run fast</button>` : nothing}
      </div>`;
    if (this.level === 1) {
      if (this.callbacks.emptyMap()) return html`
        ${action(this.preview ? 'Join the two circles with a street' : 'Draw a two-way street near farmland', road)}
        ${this.preview === null ? html`<span role="status">No preview here. Choose a dry spot near farmland.</span>` : html`
        <button @click=${() => {
          this.preview = this.callbacks.previewStreet();
          this.draw();
        }}>${this.preview || 'Preview a street'}</button>`}`;
      const models = this.callbacks.models();
      if (!models.has(0)) return action('Place a home beside the street', () => place(0));
      if (!models.has(3)) return action('Add a shop for jobs and visits', () => place(3));
      if (!models.has(9)) return html`${action('Place a farm on green farmland for shop deliveries', () => place(9))}${trip}`;
      if (!journey && this.needsBlocks) {
        if (!this.sim.first_resident()) return html`Let residents move in and find work.`;
        return action('Add a side street between homes and jobs', road);
      }
    }
    return html`
      ${this.level === 2 ? html`<strong>On time · ${challenge?.tally === 'Pending' ? 'No shifts yesterday' : challenge?.tally}</strong>
        ${journey ? 'Shift at a new home or job' : nothing}` : nothing}
      ${trip}
      ${this.level === 3 ? html`<strong>Shops supplied · ${challenge?.tally}</strong>
        ${shops.map(({ shop, at, supplied, incoming }, i) => html`
          <button @click=${() => building(...at)}>${shop} ${i + 1} · ${supplied ? 'Supplied' : 'Needs supplies'}${incoming ? ' · Delivery underway' : ''}</button>`)}` : nothing}
      ${data.numbers[2] ? action(`Place ${data.numbers[2]} more`, openUnplaced)
        : (!journey || journey.state === 'arrived') && nextTrip
          ? action(journey?.state === 'arrived' ? `Other buildings · ${nextTrip[0]}` : nextTrip[0], () => building(nextTrip[2], nextTrip[3], true)) : nothing}
    `;
  }

  refresh() {
    // Check for level-up events first.
    const lu = this.sim.take_level_up();
    if (lu.length >= 4) {
      this.callbacks.onLevelUp(lu[0], lu[1], lu[2], lu[3]);
    }

    this.root.hidden = !this.sim.deck_enabled();
    for (const link of this.links) link.hidden = this.root.hidden;
    if (this.root.hidden) return;
    const time = this.sim.time();
    const edit = this.sim.edit_revision();
    if (time === this.lastTime && edit === this.lastEdit) return;
    this.lastTime = time;
    const edited = edit !== this.lastEdit;
    if (edited) this.preview = '';
    this.lastEdit = edit;
    const card = this.sim.mission_card();
    if (card === this.lastCard && (!edited || !this.sim.generated_play())) return;
    this.lastCard = card;
    const data = JSON.parse(card) as MissionCardData;
    const { numbers: nums, badge, penalties, waiting, challenge, worker } = data;
    this.journey = data.journey;
    const [
      level,
      allPlacedFlag,
      unplacedCount,
      placedCount,
      allNewActiveFlag,
      hasInactive,
      inactiveX,
      inactiveY,
      targetFlow,
      trafficFlow,
      targetSat,
      satisfaction,
      holdProgress, completed, total, measured,
    ] = nums;

    const allPlaced = allPlacedFlag > 0.5;
    const allNewActive = allNewActiveFlag > 0.5;
    const flowOk = !!measured && trafficFlow >= targetFlow;
    const satOk = placedCount > 0 && satisfaction >= targetSat;
    const opening = level === 1 && !this.sim.scenario_name();
    const goals = [allPlaced, allNewActive, flowOk, satOk];
    if (challenge) goals.push(challenge.done);
    this.needsBlocks = level === 1 && !!challenge && !challenge.done && allPlaced;
    this.goals = goals.filter(Boolean).length;
    this.goalCount = goals.length;

    if (level !== this.level) this.unlocks = unlockNames(this.sim, level + 1);
    this.level = Math.round(level);
    const blocked = waiting.find(([reason]) => reason === 'No route');
    this.blocked = blocked ? [blocked[2], blocked[3]] : null;
    const guided = level <= 3 && this.sim.generated_play();
    this.next = guided ? () => this.guide(data) : undefined;
    this.ready = holdProgress > 0.01;
    this.badge = this.ready ? `Level up ${Math.round(holdProgress * 100)}%` : badge;

    const losses = [];
    let firstFocus: (() => void) | undefined;
    for (let i = 0; i + 4 < penalties.length; i += 5) {
      const [code, impact, hasFocus, x, y] = penalties.slice(i, i + 5);
      const focus = hasFocus > 0.5 ? () => this.callbacks.building(x, y) : undefined;
      firstFocus ??= focus;
      const label = penalty_label(Math.round(code));
      if (label) losses.push({ code, impact, label, focus });
    }

    const worstJunction = () => {
      const worst = readJunctions(this.sim.worst_junctions(1))[0];
      if (worst) this.callbacks.goTo(worst.x, worst.y);
    };
    const tone = (ready: boolean, ok: boolean) => !ready ? '' : ok ? 'ok' : 'warn';
    const focus = challenge?.focus;
    const showGoal = focus ? () => this.callbacks.goTo(...focus) : undefined;
    const primary = html`
      ${challenge ? row(challenge.done, challenge.goal,
        challenge.tally, opening ? this.callbacks.showCommute : showGoal) : nothing}
      ${opening && !guided && challenge && !challenge.done
        ? html`<div class="m-subrow">A worker must drive through a junction between home and work.</div>`
        : nothing}
    `;
    const river = level === 1 && this.sim.scenario_name() === 'river' && challenge && !challenge.done;
    const hint = data.shift_hint;
    const requirements = html`
      ${row(allPlaced, allPlaced ? 'All buildings placed' : `Place ${Math.round(unplacedCount)} more buildings`,
        '', allPlaced ? undefined : () => this.callbacks.openUnplaced())}
      ${row(allNewActive, `${completed} of ${total} new buildings with a trip`, '',
        hasInactive > 0.5 ? () => this.callbacks.building(inactiveX, inactiveY) : undefined)}
      ${!allNewActive ? html`<div class="m-subrow">To level up, finish a trip at each new building. Deliveries count too.</div>` : nothing}
      ${repeat(waiting, ([reason]) => reason, ([reason, count, x, y]) => html`
        <div class="m-subrow">
          <span class="m-sublabel">${count} · ${reason}</span>
          ${findButton(`Show ${reason}`, () => this.callbacks.building(x, y, /shift|gap|Trip underway/.test(reason)))}
        </div>`)}
      ${river || guided ? nothing : primary}
      ${row(flowOk, `${Math.round(targetFlow * 100)}% traffic flow`, measured ? pct(trafficFlow) : 'Waiting for trips',
        measured && !flowOk ? worstJunction : undefined, tone(!!measured, flowOk))}
      ${hint ? html`<div class="m-subrow">
        <span class="m-sublabel">${hint[0]}</span>
        ${findButton('Show workplace and workers', () => this.callbacks.building(...hint[1], true))}
      </div>` : nothing}
      ${measured && (!flowOk || (level === 4 && challenge && !challenge.done))
        ? html`<button class="ui-primary" @click=${this.callbacks.reviewTraffic}>Review traffic</button>` : nothing}
      ${row(satOk, `${Math.round(targetSat * 100)}% building satisfaction`,
        placedCount ? pct(satisfaction) : 'Pending', firstFocus, tone(placedCount > 0, satOk))}
      ${guided ? html`<div class="m-subrow">Satisfaction measures building needs. Happiness reflects how residents feel.</div>` : nothing}
      ${repeat(losses, loss => loss.code, ({ impact, label, focus }) => html`
        <div class="m-subrow">
          <span class="m-subval">−${pct(impact)}</span><span class="m-sublabel">${label}</span>
          ${focus ? findButton(`Focus ${label}`, focus) : nothing}
        </div>`)}
    `;
    this.crossing = river ? `${challenge.tally} arrived` : '';
    this.rows = guided ? html`
      ${primary}
      <details><summary>Other level goals</summary><div class="m-list">${requirements}</div></details>
    ` : river ? html`
      ${primary}
      <div class="m-subrow">Each worker counts once across all days, even if late. Daily results count only on-time shifts.</div>
      ${worker ? html`<button class="ui-primary" @click=${() => this.callbacks.followWorker(worker)}>Follow worker</button>` : nothing}
      <details><summary>Other level goals</summary><div class="m-list">${requirements}</div></details>
    ` : requirements;
    this.draw();
  }
}
