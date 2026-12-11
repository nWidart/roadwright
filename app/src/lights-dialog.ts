// The traffic lights of one junction, in a dialog of their own: a card for
// each phase, with its own drawing, its green, and buttons to move it, take
// it out or add another. The lights tool opens it.

import { button, element } from './dom';
import type { Sim } from './pkg/sim_wasm.js';
import { Schematic, readJunction, type Lane, type Link } from './schematic';
import { LAMPS, hex } from './theme';

/** One phase, as `light_plan` gives it. */
type PlanPhase = { name: string; green: number; clash: boolean; moves: [number, number, number][] };
type Plan = {
  phase: number;
  waiting: number[];
  stage: string;
  left: number;
  cycle: number;
  byHand: boolean;
  phases: PlanPhase[];
};

const GREEN_LIGHT = hex(LAMPS.green);
const RED_LIGHT = hex(LAMPS.red);
/** How many seconds one press of − or + takes off or adds to a green. */
const GREEN_STEP = 2;

export class LightsDialog {
  /** The junction whose lights the dialog shows, or -1. */
  private node = -1;
  private dialog: HTMLDialogElement;
  private cards: HTMLElement;
  private cycle: HTMLElement;
  private workOut: HTMLButtonElement;
  private title: HTMLElement;
  /** What the cards were last drawn from, to draw them again only when it
   *  changes. */
  private planned = '';

  constructor(
    private sim: Sim,
    private announce: (message: string) => void,
    /** Called when the lights change, so the map can show it. */
    private changed: () => void,
  ) {
    this.dialog = element('dialog', { id: 'phases', className: 'card' });
    this.dialog.setAttribute('aria-labelledby', 'phases-name');
    const head = element('header');
    this.cycle = element('span', { className: 'cycle' });
    this.workOut = button('Work out again', 'Work the phases out again from the roads', () => this.workOutPhases());
    const takeDown = button('Take down lights', '', () => {
      this.sim.set_lights(this.node, false);
      this.announce('Traffic lights taken down');
      this.changed();
      this.dialog.close();
    });
    // Takes the focus when the button that had it goes.
    this.title = element('h2', { id: 'phases-name', textContent: 'Traffic lights', tabIndex: -1 });
    head.append(this.title, this.cycle, this.workOut, takeDown, button('×', 'Close', () => this.dialog.close(), 'close'));
    this.cards = element('ol', { className: 'phase-cards' });
    const how = element('p', {
      className: 'how',
      textContent: 'Click the light on a lane to give it green or red in that phase.',
    });
    this.dialog.append(head, how, this.cards);
    this.dialog.addEventListener('close', () => (this.node = -1));
    document.body.append(this.dialog);
  }

  /** Whether the dialog is open. */
  get isOpen(): boolean {
    return this.dialog.open;
  }

  /** Shows the lights at `node`. */
  open(node: number) {
    this.node = node;
    this.planned = '';
    this.dialog.showModal();
    this.refresh();
  }

  /** Brings the dialog up to date. */
  refresh() {
    if (!this.dialog.open) return;
    const text = this.node >= 0 ? this.sim.light_plan(this.node) : '';
    if (text === '') {
      this.dialog.close();
      return;
    }
    const { lanes, links } = readJunction(this.sim, this.node);
    const plan: Plan = JSON.parse(text);
    this.cycle.textContent = `Cycle ${plan.cycle} s`;
    this.workOut.hidden = !plan.byHand;
    // Draw the cards again only when something but the time changed.
    const key = JSON.stringify([plan.phases, lanes, links]);
    if (key !== this.planned) {
      this.planned = key;
      const cards = plan.phases.map((phase, at) => this.phaseCard(phase, at, plan.phases.length, lanes, links));
      const add = element('li', { className: 'add' });
      add.append(
        button('+ Add phase', 'Add a phase', () => {
          this.sim.phase_add(this.node);
          this.afterChange();
        }),
      );
      this.cards.replaceChildren(...cards, add);
    }
    [...this.cards.children].forEach((card, at) => {
      const usage = card.querySelector('.phase-demand');
      if (usage) {
        const share = Math.round(100 * plan.phases[at].green / Math.max(1, plan.cycle));
        usage.textContent = plan.phases[at].moves.length
          ? `${plan.waiting[at]} waiting · ${share}% green`
          : 'All red · no turns served';
      }
      const now = at === plan.phase && plan.stage !== 'red';
      card.classList.toggle('now', now);
      const status = card.querySelector('.status');
      if (status) status.textContent = now ? `${plan.stage}, ${plan.left} s left` : '';
    });
  }

  private afterChange() {
    this.changed();
    this.refresh();
  }

  /** Works the phases out again from the roads, which gives no green that
   *  crosses roads at an angle. */
  private workOutPhases() {
    this.sim.phases_work_out(this.node);
    this.announce('Phases worked out again');
    this.afterChange();
    this.title.focus();
  }

  private phaseCard(phase: PlanPhase, at: number, count: number, lanes: Lane[], links: Link[]): HTMLElement {
    const card = element('li', { className: 'phase card' });
    const head = element('h3', { textContent: phase.name });
    const status = element('small', { className: 'status' });
    head.append(status);
    const view = new Schematic(lanes, 230);
    const green = new Set(phase.moves.map(([entry, exit]) => `${entry}-${exit}`));
    const permitted = new Set(phase.moves.filter((move) => move[2] === 0).map(([entry, exit]) => `${entry}-${exit}`));
    // Red first, under the green.
    for (const [entry, exit] of links) {
      if (!green.has(`${entry}-${exit}`)) view.link(entry, exit, RED_LIGHT, 2.5, { opacity: 0.3 });
    }
    for (const [entry, exit] of links) {
      const key = `${entry}-${exit}`;
      if (green.has(key)) {
        view.link(entry, exit, GREEN_LIGHT, 3.5, permitted.has(key) ? { 'stroke-dasharray': '7 4' } : {});
      }
    }
    view.svg.setAttribute('aria-label', `${phase.moves.length} ways through on green`);
    for (const lane of lanes.filter((lane) => lane.coming)) {
      const on = phase.moves.some(([entry]) => entry === lane.lane);
      const light = view.dot(lane.lane, on ? GREEN_LIGHT : RED_LIGHT, 6, { class: 'handle', role: 'button' });
      light.setAttribute('aria-label', on ? 'Green: make it red' : 'Red: make it green');
      light.addEventListener('click', () => {
        this.sim.phase_toggle_lane(at, lane.lane);
        this.afterChange();
      });
    }
    const warn = element('p', {
      className: 'warn',
      hidden: !phase.clash,
      textContent: 'Roads at an angle cross on this green. Drivers expect to share a green only with the road opposite.',
    });
    warn.append(' ', button('Work out safe phases', '', () => this.workOutPhases()));
    const seconds = element('output', { textContent: `${phase.green} s` });
    const longer = (by: number) => () => {
      this.sim.set_phase_green(this.node, at, phase.green + by);
      this.announce(`${phase.name}: ${phase.green + by} s of green`);
      this.afterChange();
    };
    const move = (by: number) => () => {
      this.sim.phase_move(this.node, at, by);
      this.afterChange();
    };
    const foot = element('p', { className: 'controls' });
    const earlier = button('◀', 'Move earlier', move(-1));
    const later = button('▶', 'Move later', move(1));
    earlier.setAttribute('aria-disabled', String(at === 0));
    later.setAttribute('aria-disabled', String(at === count - 1));
    foot.append(
      button('−', `Shorter green: ${phase.name}`, longer(-GREEN_STEP)),
      seconds,
      button('+', `Longer green: ${phase.name}`, longer(GREEN_STEP)),
      earlier,
      later,
      button('Delete', `Delete phase: ${phase.name}`, () => {
        this.sim.phase_remove(this.node, at);
        this.afterChange();
      }),
    );
    card.append(head, view.svg, element('p', { className: 'phase-demand' }), warn, foot);
    return card;
  }
}
