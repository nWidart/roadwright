// The road budget on the screen: the metres of road the crew has left, in
// the town at a glance; what a road costs, on a chip beside its length; the
// card that says how the day went, at midnight; and the free-build switch.
// The rules are in the sim.

import { element, find } from './dom';
import { readJunctions, words, type Junction } from './lost-time';
import { pay_floor, type Sim } from './pkg/sim_wasm.js';

/** Where the browser keeps the free-build switch, as it keeps the mute. */
const FREE_KEY = 'roadwright-free-build';
/** How long the day's card stays if it is left alone, ms. */
const CARD_STAYS = 15_000;
/** The chip of a preview that says how long its roads are. */
const LENGTH = /^\d+ m( of road)?$/;

/** The chips of a preview with one more for what it costs in metres of
 *  road, after the chip for its length: what it gives back if `cost` is
 *  below zero, and nothing more if it is free. */
export function priced(chips: string[], cost: number): string[] {
  if (cost === 0) return chips;
  const chip = cost > 0 ? `costs ${cost} m` : `gives back ${-cost} m`;
  const after = chips.findIndex((said) => LENGTH.test(said)) + 1;
  // With no length among them, the cost comes last.
  const at = after > 0 ? after : chips.length;
  return [...chips.slice(0, at), chip, ...chips.slice(at)];
}

/** A length of road in words, kept on one line. */
function metres(length: number): string {
  return `${length}\u00a0m`;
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

/** What the day paid, in words. Names the pay that comes with every day
 *  when it is most of what the crew earned. */
function pay({ earned }: Day): string {
  if (earned === 0) return 'Free build is on, so the day paid nothing.';
  const floor = Math.min(pay_floor(), earned);
  const said = `The crew earned ${metres(earned)} of road`;
  if (floor === earned) return `${said}: every day pays that much.`;
  return floor > earned - floor ? `${said}. ${metres(floor)} of that comes with every day.` : `${said}.`;
}

/** The budget in the glance and in the town's numbers, and the day's card. */
export class Pay {
  private glance = find('#glance-budget');
  private card = find('#day-card');
  private record = element('p');
  private toggle = element('button', { type: 'button', id: 'free-build', textContent: 'Free build' });
  private title = element('p', { id: 'day-title' });
  private went = element('p');
  private paid = element('p');
  private worst = element('button', { type: 'button', className: 'worst' });
  /** The last day the card was shown for. */
  private day: number;
  /** The junction the card names. */
  private junction: Junction | null = null;
  /** When the card goes, as `performance.now()` counts. */
  private goesAt = 0;

  constructor(
    private sim: Sim,
    /** Moves the camera to a place on the map. */
    go: (x: number, y: number) => void,
    private announce: (message: string) => void,
  ) {
    try {
      if (localStorage.getItem(FREE_KEY) === '1') sim.set_free_build(true);
    } catch {
      // Nothing kept: free build starts off.
    }
    // No card for a day that ended before the page was opened.
    this.day = readDay(sim.last_day())?.day ?? 0;

    this.toggle.setAttribute('role', 'switch');
    this.toggle.title = 'Roads cost nothing. A day pays nothing while it is on.';
    this.toggle.addEventListener('click', () => this.setFree(!sim.free_build()));
    find('#budget').append(this.record, this.toggle);

    const close = element('button', { type: 'button', className: 'close', textContent: '×', ariaLabel: 'Close' });
    this.worst.addEventListener('click', () => this.junction && go(this.junction.x, this.junction.y));
    this.card.append(this.title, close, this.went, this.paid, this.worst);
    // A press anywhere on the card but on its junction puts it away.
    this.card.addEventListener('click', (event) => {
      if (!this.worst.contains(event.target as Node)) this.putAway();
    });
    this.refresh();
  }

  /** Brings the budget up to date, shows the card when a day has ended and
   *  puts it away when it has been there a while. */
  refresh() {
    const free = this.sim.free_build();
    const left = free ? 'Free build' : `${this.sim.budget()} m of road`;
    const day = readDay(this.sim.last_day());
    if (left !== this.glance.textContent) {
      // The figure jumps when the crew spends, gets back or earns metres,
      // but not when it is first shown.
      if (this.glance.textContent && !matchMedia('(prefers-reduced-motion: reduce)').matches)
        this.glance.animate({ scale: ['1', '1.15', '1'] }, 350);
      this.glance.textContent = left;
      this.toggle.ariaChecked = String(free);
    }
    const record = day
      ? `Day ${day.day}: ${share(day, 'on time')} ${day.earned > 0 ? `Earned ${metres(day.earned)} of road.` : 'No pay: free build was on.'}`
      : free
        ? 'Free build is on: roads cost nothing and a day pays nothing.'
        : 'The crew is paid in metres of road at midnight.';
    if (record !== this.record.textContent) this.record.textContent = record;
    if (day && day.day !== this.day) this.show(day);
    if (this.card.hidden || performance.now() < this.goesAt) return;
    // It stays while it is being read with the pointer or the keyboard.
    if (!this.card.matches(':hover') && !this.card.contains(document.activeElement)) this.putAway();
  }

  /** Shows the card for the day that has just ended. It takes no focus and
   *  stops nothing. */
  private show(day: Day) {
    this.day = day.day;
    this.title.textContent = `Day ${day.day} is done`;
    this.went.textContent = share(day, 'got in on time');
    this.paid.textContent = pay(day);
    // The worst junction as the day turns, if drivers lost time at any.
    this.junction = readJunctions(this.sim.worst_junctions(1))[0] ?? null;
    this.worst.hidden = !this.junction;
    if (this.junction) {
      this.worst.textContent = `Worst junction: ${words(this.junction)}`;
      this.worst.ariaLabel = `${this.worst.textContent}. Show on the map`;
    }
    this.card.hidden = false;
    this.goesAt = performance.now() + CARD_STAYS;
    this.announce(`${this.title.textContent}. ${this.went.textContent} ${this.paid.textContent}`);
  }

  private putAway() {
    // The focus goes back to the town's button, not nowhere.
    if (this.card.contains(document.activeElement)) find('#stats-button').focus();
    this.card.hidden = true;
  }

  private setFree(on: boolean) {
    this.sim.set_free_build(on);
    try {
      localStorage.setItem(FREE_KEY, on ? '1' : '0');
    } catch {
      // Kept for this visit only.
    }
    this.announce(on ? 'Free build on: roads cost nothing' : 'Free build off: roads cost metres');
    this.refresh();
  }
}
