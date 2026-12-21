// The city level card shows each goal and where to find the next problem.

import { html, nothing, type TemplateResult } from 'lit-html';
import { repeat } from 'lit-html/directives/repeat.js';
import { find } from '../dom';
import { renderPanel } from '../panel';
import { readJunctions } from '../map/lost-time';
import { penalty_label, type Sim } from '../pkg/sim_wasm.js';
import type { MissionCard as MissionCardData } from '../panel-types';

export interface MissionCallbacks {
  expand: () => void;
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
  private badge = '';
  private crossing = '';
  private ready = false;
  blocked: [number, number] | null = null;
  goals = 0;
  goalCount = 4;
  needsBlocks = false;
  targets = '';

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
      this.draw();
    };
    renderPanel(this.root, html`
      <div class="m-head ui-row">
        <h2 class="m-title">City Level ${this.level}</h2>
        <span class="m-badge${this.ready ? ' ready' : ''}">${this.crossing || (this.collapsed ? `${this.goals}/${this.goalCount} goals` : this.badge)}</span>
        <button type="button" id="mission-toggle" class="ui-icon" aria-controls="mission-goals" aria-expanded=${!this.collapsed}
          aria-label=${this.collapsed ? 'Expand missions' : 'Collapse missions'} @click=${toggle}>${this.collapsed ? '+' : '−'}</button>
      </div>
      <div id="mission-goals" class="m-list" ?hidden=${this.collapsed}>
        ${this.rows}
        ${this.sim.tile_info()[0] ? html`<button @click=${this.callbacks.expand}>Map tiles</button>` : nothing}
      </div>
    `);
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
    this.lastEdit = edit;
    const card = this.sim.mission_card();
    if (card === this.lastCard) return;
    this.lastCard = card;
    const { numbers: nums, badge, penalties, waiting, challenge, worker } = JSON.parse(card) as MissionCardData;
    const [
      level,
      allPlacedFlag,
      unplacedCount,
      _placedCount,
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
    const satOk = !!measured && satisfaction >= targetSat;
    const opening = level === 1 && !this.sim.scenario_name();
    const goals = [allPlaced, allNewActive, flowOk, satOk];
    if (challenge) goals.push(challenge.done && !!measured);
    this.needsBlocks = level === 1 && !!challenge && !challenge.done && allPlaced;
    this.goals = goals.filter(Boolean).length;
    this.goalCount = goals.length;
    this.targets = `${total - unplacedCount}/${total} placed · ${completed}/${total} active. Targets · ${Math.round(targetFlow * 100)}% flow · ${Math.round(targetSat * 100)}% satisfaction`;

    if (challenge) this.targets += ' · ' + challenge.goal;

    this.level = Math.round(level);
    const blocked = waiting.find(([reason]) => reason === 'No route');
    this.blocked = blocked ? [blocked[2], blocked[3]] : null;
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
    const tone = (ok: boolean) => !measured ? '' : ok ? 'ok' : 'warn';
    const focus = measured && challenge?.focus;
    const showGoal = focus ? () => this.callbacks.goTo(...focus) : undefined;
    const primary = html`
      ${challenge ? row(challenge.done && !!measured, challenge.goal,
        measured || level === 1 ? challenge.tally : '', opening ? this.callbacks.showCommute : showGoal) : nothing}
      ${opening && challenge && !challenge.done
        ? html`<div class="m-subrow">A worker must drive through a junction between home and work.</div>`
        : nothing}
    `;
    const river = level === 1 && this.sim.scenario_name() === 'river' && challenge && !challenge.done;
    const requirements = html`
      ${row(allPlaced, allPlaced ? 'All buildings placed' : `Place ${Math.round(unplacedCount)} more buildings`,
        '', allPlaced ? undefined : () => this.callbacks.openUnplaced())}
      ${row(allNewActive, `${completed} of ${total} new buildings with a trip`, '',
        hasInactive > 0.5 ? () => this.callbacks.building(inactiveX, inactiveY) : undefined)}
      ${repeat(waiting, ([reason]) => reason, ([reason, count, x, y]) => html`
        <div class="m-subrow">
          <span class="m-sublabel">${count} · ${reason}</span>
          ${findButton(`Show ${reason}`, () => this.callbacks.building(x, y, /shift|gap|Trip underway/.test(reason)))}
        </div>`)}
      ${river ? nothing : primary}
      ${row(flowOk, `${Math.round(targetFlow * 100)}% traffic flow`, measured ? pct(trafficFlow) : 'Pending',
        measured && !flowOk ? worstJunction : undefined, tone(flowOk))}
      ${measured && (!flowOk || (level === 4 && challenge && !challenge.done))
        ? html`<button class="ui-primary" @click=${this.callbacks.reviewTraffic}>Review traffic</button>` : nothing}
      ${row(satOk, `${Math.round(targetSat * 100)}% building satisfaction`,
        measured || penalties.length ? pct(satisfaction) : 'Pending', firstFocus, tone(satOk))}
      ${repeat(losses, loss => loss.code, ({ impact, label, focus }) => html`
        <div class="m-subrow">
          <span class="m-subval">−${pct(impact)}</span><span class="m-sublabel">${label}</span>
          ${focus ? findButton(`Focus ${label}`, focus) : nothing}
        </div>`)}
    `;
    this.crossing = river ? `${challenge.tally} arrived` : '';
    this.rows = river ? html`
      ${primary}
      <div class="m-subrow">Each worker counts once across all days, even if late. Daily results count only on-time shifts.</div>
      ${worker ? html`<button class="ui-primary" @click=${() => this.callbacks.followWorker(worker)}>Follow worker</button>` : nothing}
      <details><summary>Other level goals</summary><div class="m-list">${requirements}</div></details>
    ` : requirements;
    this.draw();
  }
}
