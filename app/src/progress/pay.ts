// The town budget on the screen: the money the crew has left, in the town
// at a glance; what a road costs, on a chip beside its length; the last day
// in the town overview; the card that says how the day went, at midnight; and
// the free-build switch, in Settings.
// The rules are in the sim. The budget and the switch belong to the town:
// they are saved with it and come back with it, and a new town starts with
// free build off.

import { html, nothing, render } from 'lit-html';
import type { roadReport } from './road-report';
import { dailyResult, dollars, finances, result, signed, type Ledger } from '../transit/finance';
import { cityFinances } from './finances';
import { element, find, lessMotion } from '../dom';
import { readJunctions, words, type Junction } from '../map/lost-time';
import type { Sim } from '../pkg/sim_wasm.js';

export { dollars } from '../transit/finance';

/** How long the day's card stays if it is left alone, in seconds with the
 *  game running. */
const CARD_STAYS = 15;
/** The chip of a preview that says how long its roads are. */
const LENGTH = /^\d+ m( of road)?$/;

/** The chips of a preview with one more for what it costs in dollars,
 *  after the chip for its length: what it gives back if `cost` is
 *  below zero, and nothing more if it is free. */
export function priced(sim: Sim, chips: string[], cost: number): string[] {
  if (cost === 0) return chips;
  const chip = cost > 0 ? `$${cost.toLocaleString()}` : `+$${(-cost).toLocaleString()}`;
  const after = chips.findIndex((said) => LENGTH.test(said)) + 1;
  const at = after > 0 ? after : chips.length;
  const upkeep = sim.upkeep_change(cost);
  const daily = upkeep ? [signed(upkeep) + '/day upkeep'] : [];
  return [...chips.slice(0, at), chip, ...daily, ...chips.slice(at)];
}

/** How a day went, as `Sim.last_day` gives it. */
interface Day {
  day: number;
  workers: number;
  onTime: number;
  earned: number;
}

function readDay(values: Uint32Array): Day | null {
  if (values.length < 4) return null;
  const [day, workers, onTime, earned] = values;
  return { day, workers, onTime, earned };
}

/** The share of the workers who got to work on time, in words. */
function share({ workers, onTime }: Day): string {
  if (workers === 0) return 'Nobody had a shift.';
  return `${onTime} of ${workers} ${workers === 1 ? 'worker' : 'workers'} got in on time.`;
}

/** The budget in the glance and in the town's numbers, and the day's card. */
export class Pay {
  readonly finances: ReturnType<typeof cityFinances>;
  private launch = find('#open-finances');
  private cash = 0;
  private glance = find('#glance-budget');
  private card = find('#day-card');
  private record = find('#budget');
  private toggle = find<HTMLInputElement>('#free-build');
  private title = element('p', { id: 'day-title' });
  private went = element('p', { className: 'went' });
  private paid = element('p');
  private worst = element('button', { type: 'button', className: 'worst' });
  /** The last day the card was shown for. */
  private day: number;
  /** The junction the card names. */
  private junction: Junction | null = null;
  /** The seconds the card still has. */
  private staysFor = 0;

  constructor(
    private sim: Sim,
    /** Moves the camera to a place on the map. */
    go: (x: number, y: number) => void,
    private announce: (message: string) => void,
    /** Called when the budget or the switch changes, so that the map can
     *  show again what the tool in hand would do. */
    private changed: () => void,
    sandbox: boolean,
    private roads: ReturnType<typeof roadReport> | null,
  ) {
    // No card for a day that ended before the page was opened: a town that
    // was kept comes back with its last day.
    this.day = readDay(sim.last_day())?.day ?? 0;

    // Roads are always free in the sandbox.
    find('#town-settings').hidden = sandbox;
    this.toggle.addEventListener('change', () => this.setFree(this.toggle.checked));
    this.finances = cityFinances(sim);
    this.launch.onclick = this.finances.show;

    const close = element('button', { type: 'button', className: 'close', textContent: '×', ariaLabel: 'Close' });
    this.worst.addEventListener('click', () => this.roads ? this.roads.show() : this.junction && go(this.junction.x, this.junction.y));
    // A tall mission list can hide the daily report until it expires.
    if (roads) find('#mission-card').before(this.card);
    this.card.append(this.title, close, this.went, this.paid, this.worst);
    // A press anywhere on the card puts it away: on its junction too, once
    // the camera is on its way there. A click with no press is the keyboard.
    this.card.addEventListener('click', (event) => this.putAway(event.detail === 0));
    this.refresh();
  }

  /** Brings the budget up to date, shows the card when a day has ended and
   *  puts it away when it has been there a while. */
  refresh() {
    this.roads?.refresh();
    const f = finances(this.sim);
    const { free, cash } = f;
    const left = free ? 'Free build' : dollars(cash) + (f.unfunded ? ' · Service paused' : '');
    const day = readDay(this.sim.last_day());
    this.launch.hidden = free;
    const maintenance = f.midnight?.maintenance ?? 0;
    const relief = f.midnight?.relief ?? 0;
    const operating = dailyResult(day?.earned ?? 0, maintenance, f.last);
    if (left !== this.glance.textContent) {
      const first = !this.glance.textContent;
      this.glance.textContent = left;
      this.glance.toggleAttribute('data-unfunded', !free && f.unfunded > 0);
      this.toggle.checked = free;
      // The figure jumps when the crew spends, gets back or earns metres.
      // What the preview costs, or whether it is refused, may have changed
      // too. Not when the figure is first shown.
      if (!first) {
        if (!lessMotion.matches && Math.abs(cash - this.cash) >= 20) this.glance.animate({ scale: ['1', '1.15', '1'] }, 350);
        this.changed();
      }
      this.cash = cash;
    }
    const balance = `Operating result ${signed(operating)}.${day && !day.earned ? ' Free build at midnight.' : ''}`;
    this.showLastDay(day, operating, !free && f.unfunded > 0);
    if (day && day.day !== this.day) this.show(day, f.last, balance, relief);
    if (this.card.hidden || this.staysFor > 0) return;
    // It stays while it is being read: with the keyboard, or under a
    // pointer that hovers. A finger leaves a hover behind that means nothing.
    const hovered = matchMedia('(hover: hover)').matches && this.card.matches(':hover');
    if (!hovered && !this.card.contains(document.activeElement)) this.putAway();
  }

  /** The last day in the town overview. Workers who are late are the money
   *  that traffic costs, so they are shown beside the result. */
  private showLastDay(day: Day | null, operating: number, paused: boolean) {
    const missed = this.sim.missed_pay();
    this.record.hidden = !day && this.sim.free_build();
    render(html`
      ${day ? html`
        <div class="ui-row"><h3>Yesterday</h3><span>Day ${day.day}</span></div>
        <div class="ui-row">Operating result <strong data-negative=${operating < 0}>${signed(operating)}</strong></div>
        ${day.workers ? html`
          <div class="ui-row">Workers on time <strong>${day.onTime} of ${day.workers}</strong></div>
          <progress max=${day.workers} .value=${day.onTime} aria-hidden="true"></progress>` : nothing}
        ${!day.earned ? html`<p>Free build was on at midnight, so the day paid nothing.</p>`
          : missed ? html`<p>Late arrivals cost the town ${dollars(missed)}.</p>` : nothing}`
        : html`<p>The first daily result arrives at midnight.</p>`}
      ${paused ? html`<p data-warning>Bus service paused for lack of funds. Resume it in the line manager.</p>` : nothing}
    `, this.record);
  }

  /** Counts `seconds` towards the time the card stays. Called only while
   *  the game runs, so a pause does not use up the card's time. */
  pass(seconds: number) {
    this.staysFor -= seconds;
  }

  /** Shows the card for the day that has just ended. It takes no focus and
   *  stops nothing. */
  private show(day: Day, last: Ledger | null, balance: string, relief: number) {
    this.day = day.day;
    this.title.textContent = `Day ${day.day} is done`;
    this.went.textContent = share(day);
    const missed = this.sim.missed_pay();
    const shifts = missed ? ' Missed shift income: ' + dollars(missed) + '.' : '';
    const details = [];
    if (last?.deliveries) details.push('deliveries ' + signed(last.deliveries));
    if (last && (last.fares || last.funding || last.costs)) details.push('buses ' + signed(result(last)));
    const included = details.length ? ' Includes ' + details.join(' and ') + '.' : '';
    const aid = relief ? ' Separate repair relief ' + signed(relief) + '.' : '';
    this.paid.textContent = balance + included + aid + shifts;
    // The worst junction as the day turns, if drivers lost time at any.
    this.junction = this.roads ? null : readJunctions(this.sim.worst_junctions(1))[0] ?? null;
    this.worst.hidden = !this.junction;
    if (this.junction) {
      this.worst.textContent = `Worst junction: ${words(this.junction)}`;
      this.worst.ariaLabel = `${this.worst.textContent}. Show on the map`;
    }
    if (this.roads) {
      const note = this.roads.daily();
      this.worst.classList.add('road-summary');
      this.worst.hidden = !note;
      this.worst.textContent = note;
      this.worst.ariaLabel = note.replace(/\.$/, '') + '. Show road report';
    }
    this.card.hidden = false;
    this.staysFor = CARD_STAYS;
    this.announce(`${this.title.textContent}. ${this.went.textContent} ${this.paid.textContent}`);
  }

  /** Puts the card away. After a press with the pointer the keys are the
   *  game's again. After one with the keyboard, `byKey`, the focus goes to
   *  the town's button, not nowhere. */
  putAway(byKey = false) {
    const held = document.activeElement;
    if (held instanceof HTMLElement && this.card.contains(held)) {
      if (byKey) find('#stats-button').focus();
      else held.blur();
    }
    this.card.hidden = true;
  }

  setFree(on: boolean) {
    this.sim.set_free_build(on);
    this.announce(on ? 'Free build on: roads cost nothing' : 'Free build off: roads cost money');
    this.refresh();
  }
}
