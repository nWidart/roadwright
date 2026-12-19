// The traffic lights of one junction, in a dialog of their own: a card for
// each phase, with its own drawing, its green, and buttons to move it, take
// it out or add another. The lights tool opens it.

import { TURNS } from './junction-panel';
import { html, render } from 'lit-html';
import { guard } from 'lit-html/directives/guard.js';
import { button, element, setText } from '../dom';
import { step_seconds, type Sim } from '../pkg/sim_wasm.js';
import { Schematic, readJunction, entryName, pressable, type Lane, type Link } from './schematic';
import { LAMPS, hex } from '../theme';
import type { LightPlan as Plan, PlanPhase } from '../panel-types';

const GREEN_LIGHT = hex(LAMPS.green);
const RED_LIGHT = hex(LAMPS.red);
/** How many seconds one press of − or + takes off or adds to a green. */
const GREEN_STEP = 2;

function seconds(ticks: number) {
  return Number((ticks * step_seconds()).toFixed(1));
}

export class LightsDialog {
  /** The junction whose lights the dialog shows, or -1. */
  private node = -1;
  private dialog: HTMLDialogElement;
  private cards: HTMLElement;
  private cycle: HTMLElement;
  private period = element('strong');
  private workOut: HTMLButtonElement;
  private title: HTMLElement;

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
    }, 'ui-danger');
    // Takes the focus when the button that had it goes.
    this.title = element('h2', { id: 'phases-name', textContent: 'Traffic lights', tabIndex: -1 });
    head.append(this.title, this.cycle, this.workOut, takeDown, button('×', 'Close', () => this.dialog.close(), 'close ui-icon'));
    this.cards = element('ol', { className: 'phase-cards' });
    const how = element('p', {
      className: 'how',
      textContent: 'Choose a lane light to switch between red and green. Directions show where traffic comes from. Dashed turns give way. Use Enter or Space on the keyboard.',
    });
    const guide = element('p', { className: 'measurements' });
    guide.append(
      this.period,
      ' · Peak counts vehicles waiting below 1 m/s. Green use counts traffic crossing at 1 m/s or faster. Edits reset history.',
    );
    this.dialog.append(head, how, guide, this.cards);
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
    setText(this.cycle, `Cycle ${plan.cycle} s`);
    this.workOut.hidden = !plan.byHand;
    const samples = plan.history[0]?.samples ?? 0;
    setText(this.period, samples ? `Last ${seconds(samples)} s (120 s max)` : 'Run to measure up to 120 s');
    // Phases have no stable IDs. The controls and lane handles act on
    // positions in the plan, even when two phases have identical turns.
    const roads = JSON.stringify([lanes, links]);
    const add = () => {
      this.sim.phase_add(this.node);
      this.afterChange();
    };
    render(html`
      ${plan.phases.map((phase, at) => this.phaseCard(plan, phase, at,
        guard([roads, JSON.stringify(phase.moves)], () => this.diagram(phase, at, lanes, links))))}
      <li class="add"><button type="button" aria-label="Add a phase" @click=${add}>+ Add phase</button></li>
    `, this.cards);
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

  private diagram(phase: PlanPhase, at: number, lanes: Lane[], links: Link[]) {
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
      const light = view.dot(lane.lane, on ? GREEN_LIGHT : RED_LIGHT, 8, {
        class: 'handle', role: 'button', tabindex: 0, 'data-lane': lane.lane,
        'aria-label': `Green for ${entryName(lane).toLowerCase()}`, 'aria-pressed': String(on),
      });
      pressable(light, () => {
        const focused = document.activeElement === light;
        this.sim.phase_toggle_lane(at, lane.lane);
        this.afterChange();
        if (focused) {
          this.cards.children[at]?.querySelector<SVGElement>(`[data-lane="${lane.lane}"]`)?.focus({ preventScroll: true });
        }
      });
    }
    return view.svg;
  }

  private phaseCard(plan: Plan, phase: PlanPhase, at: number, diagram: ReturnType<typeof guard>) {
    const { samples, peak, green, used } = plan.history[at];
    const directions = new Set(phase.moves.map(([from, to]) => this.sim.lane_turning(from, to)));
    const turns = phase.moves.length > 0;
    const share = Math.round(100 * phase.green / plan.cycle);
    const queue = `${plan.waiting[at]} waiting · Peak ${samples ? peak : '—'}`;
    const percent = green ? 100 * used / green : 0;
    const use = green
      ? `Green · ${Math.round(percent)}% used · ${seconds(used)} of ${seconds(green)} s`
      : 'No green measured yet';
    const now = at === plan.phase && plan.stage !== 'red';
    const stage = turns ? plan.stage : 'all red';
    const timing = turns ? 'green' : 'hold';
    const count = plan.phases.length;
    const longer = (by: number) => () => {
      this.sim.set_phase_green(this.node, at, phase.green + by);
      this.afterChange();
      const updated = this.cards.children[at];
      const duration = updated.querySelector('output')!.textContent;
      this.announce(`${phase.name}: ${duration} · ${this.cycle.textContent}`);
    };
    const move = (by: number) => () => {
      if (at + by < 0 || at + by >= count) return;
      this.sim.phase_move(this.node, at, by);
      this.afterChange();
    };
    const remove = () => {
      this.sim.phase_remove(this.node, at);
      this.afterChange();
      // The next phase can now occupy the same Delete button.
      this.title.focus();
    };
    return html`<li class="phase${now ? ' now' : ''}">
      <h3>${phase.name}<small class="status">${now ? `${stage}, ${plan.left} s left` : ''}</small></h3>
      <p class="how">${[1, 2, 3, 0].filter(t => directions.has(t)).map(t => TURNS[t]).join(' · ')}
        ${directions.has(0) ? ' · U-turns give way. Each lane can use only its connected exits.' : ''}</p>
      ${diagram}
      <div class="phase-demand">
        <strong class="queue">${turns ? queue : 'All red · no turns served'}</strong>
        <span class="use">${turns ? use : 'No green to measure'}</span>
        <span class="use-bar" ?hidden=${!green} style="--used: ${percent}%"></span>
        <span class="share">${turns ? `Planned green · ${share}% of cycle` : 'Hold all lanes on red'}</span>
      </div>
      <p class="warn ui-feedback" data-warning ?hidden=${!phase.clash}>
        Roads at an angle cross on this green. Drivers expect to share a green only with the road opposite.
        <button type="button" @click=${() => this.workOutPhases()}>Work out safe phases</button>
      </p>
      <p class="controls">
        <span class="ui-stepper">
          <button type="button" aria-label="Shorter ${timing}: ${phase.name}" @click=${longer(-GREEN_STEP)}>−</button>
          <output>${phase.green} s</output>
          <button type="button" aria-label="Longer ${timing}: ${phase.name}" @click=${longer(GREEN_STEP)}>+</button>
        </span>
        <button type="button" aria-label="Move earlier" aria-disabled=${at === 0} @click=${move(-1)}>◀</button>
        <button type="button" aria-label="Move later" aria-disabled=${at === count - 1} @click=${move(1)}>▶</button>
        <button type="button" class="ui-danger" aria-label="Delete phase: ${phase.name}" @click=${remove}>Delete</button>
      </p>
    </li>`;
  }
}
