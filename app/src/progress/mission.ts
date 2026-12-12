// The City Level Mission Card (top-left): tracks the four goals required to
// progress levels—all buildings placed, active trips at every new building,
// traffic flow %, and itemized building satisfaction %—each with a 🔍 button
// that focuses the exact problem on the map.

import { element, find } from '../dom';
import { readJunctions } from '../map/lost-time';
import { penalty_label, type Sim } from '../pkg/sim_wasm.js';

export interface MissionCallbacks {
  goTo: (x: number, y: number) => void;
  building: (x: number, y: number, people?: boolean) => void;
  openUnplaced: () => void;
  onLevelUp: (level: number, money: number, tileTokens: number, buildingsAdded: number) => void;
}

export function searchIcon(): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 20 20');
  svg.setAttribute('aria-hidden', 'true');
  const circle = document.createElementNS(ns, 'circle');
  circle.setAttribute('cx', '8.5');
  circle.setAttribute('cy', '8.5');
  circle.setAttribute('r', '5.5');
  const line = document.createElementNS(ns, 'path');
  line.setAttribute('d', 'M12.8 12.8 L17 17');
  svg.append(circle, line);
  return svg;
}

function checkDot(done: boolean): HTMLSpanElement {
  const dot = element('span', { className: done ? 'm-dot done' : 'm-dot' });
  dot.textContent = done ? '✓' : '';
  return dot;
}

function pct(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

export class MissionCard {
  private root: HTMLElement;
  private titleEl: HTMLElement;
  private badgeEl: HTMLElement;
  private listEl: HTMLElement;
  private lastTime = -1;
  private lastEdit = -1;
  private lastSignature = '';
  private toggle = element('button', { type: 'button', id: 'mission-toggle', ariaLabel: 'Collapse missions', ariaExpanded: 'true', textContent: '−' });
  private collapsed = false;
  private badge = '';
  blocked: [number, number] | null = null;
  goals = 0;
  goalCount = 4;
  needsBlocks = false;
  targets = '';

  constructor(
    private sim: Sim,
    private callbacks: MissionCallbacks,
  ) {
    this.root = find('#mission-card');
    const head = element('div', { className: 'm-head' });
    this.titleEl = element('span', { className: 'm-title' });
    this.badgeEl = element('span', { className: 'm-badge' });
    head.append(this.titleEl, this.badgeEl, this.toggle);
    this.toggle.addEventListener('click', () => {
      this.collapsed = !this.collapsed;
      this.toggle.ariaExpanded = String(!this.collapsed);
      this.toggle.ariaLabel = this.collapsed ? 'Expand missions' : 'Collapse missions';
      this.toggle.textContent = this.collapsed ? '+' : '−';
      this.listEl.hidden = this.collapsed;
      this.showBadge();
    });
    this.listEl = element('div', { className: 'm-list' });
    this.root.replaceChildren(head, this.listEl);
    this.refresh();
  }

  private showBadge() {
    this.badgeEl.textContent = this.collapsed ? `${this.goals}/${this.goalCount} goals` : this.badge;
  }

  refresh() {
    // Check for level-up events first.
    const lu = this.sim.take_level_up();
    if (lu.length >= 4) {
      this.callbacks.onLevelUp(lu[0], lu[1], lu[2], lu[3]);
    }

    this.root.hidden = !this.sim.deck_enabled();
    if (this.root.hidden) return;
    const time = this.sim.time();
    const edit = this.sim.edit_revision();
    if (time === this.lastTime && edit === this.lastEdit) return;
    this.lastTime = time;
    this.lastEdit = edit;
    const { numbers: nums, badge, penalties, waiting, challenge } = JSON.parse(this.sim.mission_card()) as {
      numbers: number[];
      challenge: {goal: string; done: boolean; tally: string} | null;
      badge: string;
      penalties: number[];
      waiting: [string, number, number, number][];
    };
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
    const satOk = !!measured && satisfaction >= targetSat;
    const goals = [allPlaced, allNewActive, flowOk, satOk];
    if (challenge) goals.push(challenge.done && !!measured);
    this.needsBlocks = level === 1 && !!challenge && !challenge.done && allPlaced;
    this.goals = goals.filter(Boolean).length;
    this.goalCount = goals.length;
    this.targets = `${total - unplacedCount}/${total} placed · ${completed}/${total} active. Targets · ${Math.round(targetFlow * 100)}% flow · ${Math.round(targetSat * 100)}% satisfaction`;

    if (challenge) this.targets += ' · ' + challenge.goal;

    // Avoid rebuilding DOM on identical rounded values.
    const penSig = Array.from(penalties)
      .map((v, i) => (i % 5 === 1 ? v.toFixed(3) : Math.round(v)))
      .join(',');
    const sig = [
      level,
      allPlaced,
      unplacedCount,
      placedCount,
      allNewActive,
      flowOk,
      trafficFlow.toFixed(3),
      satOk,
      satisfaction.toFixed(3),
      Math.round(holdProgress * 20),
      badge,
      penSig, completed, total, measured, JSON.stringify(waiting), JSON.stringify(challenge),
    ].join('|');
    if (sig === this.lastSignature) return;
    this.lastSignature = sig;

    this.titleEl.textContent = `City Level ${Math.round(level)}`;
    const blocked = waiting.find(([reason]) => reason === "No route");
    this.blocked = blocked ? [blocked[2], blocked[3]] : null;
    this.badge = holdProgress > 0.01 ? `Level up ${Math.round(holdProgress * 100)}%` : `🔒 ${badge}`;
    this.showBadge();
    this.badgeEl.classList.toggle('ready', holdProgress > 0.01);

    const rows: HTMLElement[] = [];

    // 1. All buildings placed
    const placedText = allPlaced
      ? 'All buildings placed'
      : `Place ${Math.round(unplacedCount)} more buildings`;
    rows.push(
      this.makeRow(allPlaced, placedText, '', !allPlaced ? () => this.callbacks.openUnplaced() : null),
    );

    // 2. Trip taken by every new building
    rows.push(
      this.makeRow(
        allNewActive,
        `${completed} of ${total} new buildings with a trip`,
        '',
        hasInactive > 0.5 ? () => this.callbacks.building(inactiveX, inactiveY) : null,
      ),
    );

    for (const [reason, count, x, y] of waiting) {
      const row = element('div', { className: 'm-subrow' });
      const label = element('span', { className: 'm-sublabel', textContent: `${count} · ${reason}` });
      const find = element('button', { type: 'button', className: 'm-find', ariaLabel: `Show ${reason}` });
      find.append(searchIcon());
      find.addEventListener('click', () => this.callbacks.building(x, y, /shift|gap|Trip underway/.test(reason)));
      row.append(label, find);
      rows.push(row);
    }

    if (challenge) {
      rows.push(this.makeRow(challenge.done && !!measured, challenge.goal,
        measured || level === 1 ? challenge.tally : '', null));
    }
    // 3. Traffic flow %
    rows.push(
      this.makeRow(
        flowOk,
        `${Math.round(targetFlow * 100)}% traffic flow`,
        measured ? pct(trafficFlow) : "Pending",
        measured ? () => {
          const worst = readJunctions(this.sim.worst_junctions(1))[0];
          if (worst) this.callbacks.goTo(worst.x, worst.y);
        } : null,
        !measured ? '' : flowOk ? 'ok' : 'warn',
      ),
    );

    // 4. Building satisfaction %
    let firstFocus: [number, number] | null = null;
    const subRows: HTMLElement[] = [];
    for (let i = 0; i + 4 < penalties.length; i += 5) {
      const code = Math.round(penalties[i]);
      const impact = penalties[i + 1];
      const hasFocus = penalties[i + 2] > 0.5;
      const fx = penalties[i + 3];
      const fy = penalties[i + 4];
      if (hasFocus && !firstFocus) firstFocus = [fx, fy];
      const label = penalty_label(code);
      if (!label) continue;
      const sub = element('div', { className: 'm-subrow' });
      const val = element('span', { className: 'm-subval', textContent: pct(impact) });
      const txt = element('span', { className: 'm-sublabel', textContent: label });
      sub.append(val, txt);
      if (hasFocus) {
        const btn = element('button', {
          type: 'button',
          className: 'm-find',
          ariaLabel: `Focus ${label}`,
        });
        btn.append(searchIcon());
        btn.addEventListener('click', () => this.callbacks.building(fx, fy));
        sub.append(btn);
      }
      subRows.push(sub);
    }

    rows.push(
      this.makeRow(
        satOk,
        `${Math.round(targetSat * 100)}% building satisfaction`,
        measured || penalties.length ? pct(satisfaction) : "Pending",
        firstFocus ? () => firstFocus && this.callbacks.building(firstFocus[0], firstFocus[1]) : null,
        !measured ? '' : satOk ? 'ok' : 'warn',
      ),
    );

    const focused = this.listEl.contains(document.activeElement) ? document.activeElement?.ariaLabel : null;
    this.listEl.replaceChildren(...rows, ...subRows);
    if (focused) Array.from(this.listEl.querySelectorAll('button')).find(b => b.ariaLabel === focused)?.focus({ preventScroll: true });
  }

  private makeRow(
    done: boolean,
    label: string,
    value: string,
    onFocus: (() => void) | null,
    tone: 'ok' | 'warn' | '' = '',
  ): HTMLElement {
    const row = element('div', { className: 'm-row' });
    const text = element('span', { className: 'm-label', textContent: label });
    row.append(checkDot(done), text);
    if (value) {
      const val = element('span', { className: `m-val ${tone}`, textContent: value });
      row.append(val);
    }
    if (onFocus) {
      const btn = element('button', {
        type: 'button',
        className: 'm-find',
        ariaLabel: `Show ${label}`,
      });
      btn.append(searchIcon());
      btn.addEventListener('click', onFocus);
      row.append(btn);
    }
    return row;
  }
}
