// The City Level Mission Card (top-left): tracks the four goals required to
// progress levels—all buildings placed, active trips at every new building,
// traffic flow %, and itemized building satisfaction %—each with a 🔍 button
// that focuses the exact problem on the map.

import { element, find } from './dom';
import { readJunctions } from './lost-time';
import { penalty_label, type Sim } from './pkg/sim_wasm.js';

export interface MissionCallbacks {
  goTo: (x: number, y: number) => void;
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
  private lastSignature = '';

  constructor(
    private sim: Sim,
    private callbacks: MissionCallbacks,
  ) {
    this.root = find('#mission-card');
    const head = element('div', { className: 'm-head' });
    this.titleEl = element('span', { className: 'm-title' });
    this.badgeEl = element('span', { className: 'm-badge' });
    head.append(this.titleEl, this.badgeEl);
    this.listEl = element('div', { className: 'm-list' });
    this.root.replaceChildren(head, this.listEl);
    this.refresh();
  }

  refresh() {
    // Check for level-up events first.
    const lu = this.sim.take_level_up();
    if (lu.length >= 4) {
      this.callbacks.onLevelUp(lu[0], lu[1], lu[2], lu[3]);
    }

    const nums = this.sim.mission_numbers();
    if (nums.length < 13) return;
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
      holdProgress,
    ] = nums;

    const allPlaced = allPlacedFlag > 0.5;
    const allNewActive = allNewActiveFlag > 0.5;
    const flowOk = trafficFlow >= targetFlow;
    const satOk = satisfaction >= targetSat;
    const badge = this.sim.mission_badge();
    const penalties = this.sim.mission_penalties();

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
      penSig,
    ].join('|');
    if (sig === this.lastSignature) return;
    this.lastSignature = sig;

    this.titleEl.textContent = `City Level ${Math.round(level)}`;
    this.badgeEl.textContent = holdProgress > 0.01 ? `Level up ${Math.round(holdProgress * 100)}%` : `🔒 ${badge}`;
    this.badgeEl.classList.toggle('ready', holdProgress > 0.01);

    const rows: HTMLElement[] = [];

    // 1. All buildings placed
    const placedText = allPlaced
      ? 'All buildings placed'
      : `All buildings placed (${Math.round(unplacedCount)} left)`;
    rows.push(
      this.makeRow(allPlaced, placedText, '', !allPlaced ? () => this.callbacks.openUnplaced() : null),
    );

    // 2. Trip taken by every new building
    rows.push(
      this.makeRow(
        allNewActive,
        'Trip taken by every new building',
        '',
        hasInactive > 0.5 ? () => this.callbacks.goTo(inactiveX, inactiveY) : null,
      ),
    );

    // 3. Traffic flow %
    rows.push(
      this.makeRow(
        flowOk,
        `${Math.round(targetFlow * 100)}% traffic flow`,
        pct(trafficFlow),
        () => {
          const worst = readJunctions(this.sim.worst_junctions(1))[0];
          if (worst) this.callbacks.goTo(worst.x, worst.y);
        },
        flowOk ? 'ok' : 'warn',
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
        btn.addEventListener('click', () => this.callbacks.goTo(fx, fy));
        sub.append(btn);
      }
      subRows.push(sub);
    }

    rows.push(
      this.makeRow(
        satOk,
        `${Math.round(targetSat * 100)}% building satisfaction`,
        pct(satisfaction),
        firstFocus ? () => firstFocus && this.callbacks.goTo(firstFocus[0], firstFocus[1]) : null,
        satOk ? 'ok' : 'warn',
      ),
    );

    this.listEl.replaceChildren(...rows, ...subRows);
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
