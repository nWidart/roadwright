// The town budget on the screen: the money the crew has left, in the town
// at a glance; what a road costs, on a chip beside its length; the
// card that says how the day went, at midnight; and the free-build switch.
// The rules are in the sim. The budget and the switch belong to the town:
// they are saved with it and come back with it, and a new town starts with
// free build off.

import type { roadReport } from './road-report';
import { dollars, finances, result, signed, type Ledger } from '../transit/finance';
import { cityFinances } from './finances';
import { accounts } from './accounts';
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
function share({ workers, onTime }: Day, ending: string): string {
  if (workers === 0) return 'Nobody had a shift.';
  return `${onTime} of ${workers} ${workers === 1 ? 'worker' : 'workers'} ${ending}.`;
}

function pay(day: Day, maintenance: number, relief: number): string {
  if (!day.earned) return 'Free build is on, so the day paid nothing.';
  const amount = day.earned - maintenance + relief;
  const paid = amount >= 0 ? 'The crew earned ' + dollars(amount) : 'Paid ' + dollars(-amount);
  if (relief) return paid + ' after upkeep. Repair relief covered ' + dollars(relief) + '.';
  return paid + (maintenance ? ' after ' + dollars(maintenance) + ' upkeep.' : '.');
}

/** The budget in the glance and in the town's numbers, and the day's card. */
export class Pay {
  readonly finances: ReturnType<typeof cityFinances>;
  private launch = element('button', { type: 'button', textContent: 'City finances', id: 'open-finances' });
  private accounts = element('details', { id: 'accounts' });
  private cash = 0;
  private glance = find('#glance-budget');
  private card = find('#day-card');
  private record = element('p');
  private toggle = element('button', { type: 'button', id: 'free-build', textContent: 'Free build' });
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

    // What the switch does, in words that are always there: a finger and
    // the keyboard see no tooltip.
    const about = element('p', {
      id: 'free-build-about',
      textContent: 'With free build on, roads and buses cost nothing and a day pays nothing.',
    });
    // Roads are always free in the sandbox.
    this.toggle.hidden = sandbox;
    this.toggle.setAttribute('role', 'switch');
    this.toggle.setAttribute('aria-describedby', about.id);
    this.toggle.addEventListener('click', () => this.setFree(!sim.free_build()));
    this.finances = cityFinances(sim);
    this.launch.setAttribute('aria-haspopup', 'dialog');
    this.launch.onclick = this.finances.show;
    find('#budget').append(this.record, this.launch, this.accounts, this.toggle, about);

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
    this.accounts.hidden = free;
    const maintenance = f.midnight?.maintenance ?? 0;
    const relief = f.midnight?.relief ?? 0;
    const net = (day?.earned ?? 0) - maintenance + relief;
    if (!free && (!this.accounts.childNodes.length || this.accounts.open)) accounts(this.accounts, f, day?.earned ?? 0);
    if (left !== this.glance.textContent) {
      const first = !this.glance.textContent;
      this.glance.textContent = left;
      this.glance.toggleAttribute('data-unfunded', !free && f.unfunded > 0);
      this.toggle.ariaChecked = String(free);
      // The figure jumps when the crew spends, gets back or earns metres.
      // What the preview costs, or whether it is refused, may have changed
      // too. Not when the figure is first shown.
      if (!first) {
        if (!lessMotion.matches && Math.abs(cash - this.cash) >= 20) this.glance.animate({ scale: ['1', '1.15', '1'] }, 350);
        this.changed();
      }
      this.cash = cash;
    }
    const balance = net >= 0 ? `Earned ${dollars(net)}.` : `Paid ${dollars(-net)} after upkeep.`;
    const record = day
      ? `Day ${day.day} · ${share(day, 'on time')} ${day.earned ? balance : 'Free build was on.'}`
      : free ? 'Free build is on.'
      : this.sim.deck_enabled() ? 'Level up to earn more money and unlock map tiles.'
      : 'The crew gets paid at the end of each day.';
    if (record !== this.record.textContent) this.record.textContent = record;
    if (day && day.day !== this.day) this.show(day, f.last, maintenance, relief);
    if (this.card.hidden || this.staysFor > 0) return;
    // It stays while it is being read: with the keyboard, or under a
    // pointer that hovers. A finger leaves a hover behind that means nothing.
    const hovered = matchMedia('(hover: hover)').matches && this.card.matches(':hover');
    if (!hovered && !this.card.contains(document.activeElement)) this.putAway();
  }

  /** Counts `seconds` towards the time the card stays. Called only while
   *  the game runs, so a pause does not use up the card's time. */
  pass(seconds: number) {
    this.staysFor -= seconds;
  }

  /** Shows the card for the day that has just ended. It takes no focus and
   *  stops nothing. */
  private show(day: Day, last: Ledger | null, maintenance: number, relief: number) {
    this.day = day.day;
    this.title.textContent = `Day ${day.day} is done`;
    this.went.textContent = share(day, 'got in on time');
    const missed = this.sim.missed_pay();
    const shifts = missed ? ' Missed shift income: ' + dollars(missed) + '.' : '';
    this.paid.textContent = pay(day, maintenance, relief) + shifts + (last && (last.fares || last.funding || last.costs)
      ? ' Bus service ' + signed(result(last)) + '.' : '');
    // The worst junction as the day turns, if drivers lost time at any.
    this.junction = this.roads ? null : readJunctions(this.sim.worst_junctions(1))[0] ?? null;
    this.worst.hidden = !this.junction;
    if (this.junction) {
      this.worst.textContent = `Worst junction: ${words(this.junction)}`;
      this.worst.ariaLabel = `${this.worst.textContent}. Show on the map`;
    }
    if (this.roads) {
      const note = this.roads.daily();
      this.worst.hidden = !note;
      this.worst.textContent = note;
      this.worst.ariaLabel = note + '. Show road report';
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
