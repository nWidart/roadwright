// The traffic lights of one junction, in a dialog of their own: a card for
// each phase, with its own drawing, its green, and buttons to move it, take
// it out or add another. The lights tool opens it.

import { beforeTiming, phaseLayout, reading, type Before } from './signal-readings';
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
  /** The junction selected while the editor is open. */
  private node = -1;
  private dialog: HTMLDialogElement;
  private cards: HTMLElement;
  private cycle: HTMLElement;
  private period = element('strong');
  private workOut: HTMLButtonElement;
  private title: HTMLElement;

  private help = element('details');
  private guide = element('p', { className: 'measurements' });
  private how = element('p', { className: 'how' });
  private current = element('p', { className: 'current' });
  private before?: Before;
  private layout = '';
  private wide = matchMedia('(min-width: 821px) and (min-height: 600px)');
  private revision = -1;
  private approaches: Lane[] = [];

  constructor(
    private sim: Sim,
    private announce: (message: string) => void,
    /** Called when the lights change, so the map can show it. */
    private changed: () => void,
    private centre: (x: number, y: number) => void,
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
    head.append(this.title, this.cycle, this.workOut, takeDown, button('×', 'Close', () => this.close(true), 'close ui-icon'));
    this.cards = element('ol', { className: 'phase-cards' });
    this.how.textContent = 'Choose a lane light to switch between red and green. Directions show where traffic comes from. Dashed turns give way. Use Enter or Space on the keyboard.';
    const locate = button('Find junction', '', () => this.locate(), 'locate');
    head.append(locate);
    this.dialog.append(head, this.current, this.guide, this.help, this.cards);

    // Undo or a map edit can change the lanes between two panel refreshes.
    this.dialog.addEventListener('click', event => {
      if (!this.docked || this.revision === this.sim.edit_revision()) return;
      event.stopImmediatePropagation();
      this.refresh();
    }, true);
    this.wide.addEventListener('change', () => {
      if (!this.isOpen || !this.sim.generated_play()) return;
      const focus = document.activeElement;
      this.dialog.close();
      this.show();
      if (focus instanceof HTMLElement || focus instanceof SVGElement) focus.focus();
    });
    document.body.append(this.dialog);
  }

  /** Whether the dialog is open. */
  get isOpen(): boolean {
    return this.dialog.open;
  }

  /** Shows the lights at `node`. */
  open(node: number) {
    if (this.isOpen && this.node === node) return this.locate();
    this.node = node;
    this.before = undefined;
    this.show();
    this.cards.scrollTop = 0;
    if (this.docked) {
      this.locate();
      this.title.focus();
    }
  }

  get docked() {
    return this.isOpen && this.dialog.classList.contains('docked');
  }

  private show() {
    const dock = this.sim.generated_play() && this.wide.matches;
    this.dialog.classList.toggle('docked', dock);
    this.current.hidden = !dock;
    const measures = 'Peak counts vehicles waiting below 1 m/s. Green use counts traffic crossing at 1 m/s or faster.';
    this.help.hidden = !dock;
    this.help.open = false;
    if (dock) {
      this.guide.replaceChildren(this.period, ' · Edits reset live readings.');
      this.help.replaceChildren(element('summary', { textContent: 'How to read the lights' }), this.how,
        element('p', { className: 'how', textContent: measures }));
    } else {
      this.guide.before(this.how);
      this.guide.replaceChildren(this.period, ' · ' + measures + ' Edits reset history.');
    }
    if (dock) this.dialog.show();
    else this.dialog.showModal();
    this.refresh();
  }

  private locate() {
    if (!this.docked || !this.sim.has_lights(this.node)) return;
    const [x, y] = this.sim.node_position(this.node);
    this.centre(x, y);
  }

  close(returnToMap = false) {
    if (returnToMap && this.docked) {
      this.locate();
      this.dialog.close();
      document.querySelector<HTMLCanvasElement>('canvas[role=application]')?.focus({ preventScroll: true });
    } else this.dialog.close();
  }

  /** Match the stop lines against the live lamps the map already draws. */
  get selected() {
    if (!this.docked) return -1;
    if (this.revision !== this.sim.edit_revision()) this.refresh();
    return this.docked ? this.node : -1;
  }

  isApproach(x: number, y: number) {
    return this.approaches.some(lane => Math.abs(lane.x - x) < 0.01 && Math.abs(lane.y - y) < 0.01);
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
    this.revision = this.sim.edit_revision();
    if (this.sim.generated_play()) {
      this.layout = phaseLayout(this.node, roads, plan.phases);
      if (this.before?.layout !== this.layout) this.before = undefined;
      this.approaches = lanes.filter(lane => lane.coming);
      const active = plan.phases[plan.phase];
      const label = plan.stage === 'red' || !active?.moves.length ? 'All red' : `${active.name} · ${plan.stage}`;
      setText(this.current, `${label} · ${plan.left} s left`);
    }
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

  private afterChange(timing = false) {
    if (!timing) this.before = undefined;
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
    const before = this.before && reading(this.before, at, step_seconds());
    const longer = (by: number) => () => {
      const revision = this.sim.edit_revision();
      if (revision !== this.revision) return this.refresh();
      const latest: Plan | undefined = this.sim.generated_play() ? JSON.parse(this.sim.light_plan(this.node)) : undefined;
      this.sim.set_phase_green(this.node, at, phase.green + by);
      if (latest && revision !== this.sim.edit_revision()) {
        this.before = beforeTiming(this.before, this.layout, latest);
      }
      this.afterChange(true);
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
      ${before ? html`<p class="before">${before}</p>` : ''}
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
