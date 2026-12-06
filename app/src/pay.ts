// The road budget on the screen: the metres of road the crew has left, in
// the town at a glance; what a road costs, on a chip beside its length; the
// card that says how the day went, at midnight; and the free-build switch.
// The rules are in the sim. The budget and the switch belong to the town:
// they are saved with it and come back with it, and a new town starts with
// free build off.

import { element, find, lessMotion } from './dom';
import { readJunctions, words, type Junction } from './lost-time';
import { pay_floor, type Sim } from './pkg/sim_wasm.js';

/** How long the day's card stays if it is left alone, in seconds with the
 *  game running. */
const CARD_STAYS = 15;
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
export function metres(length: number): string {
  return `${length}\u00a0m`;
}

/** How a day went, as `Sim.last_day` gives it. */
interface Day {
  day: number;
  workers: number;
  onTime: number;
  earned: number;
  /** The crossings by through drivers that ended that day, how many were
   *  in good time, and the toll they paid. */
  crossings: number;
  inGoodTime: number;
  toll: number;
}

function readDay(values: Uint32Array): Day | null {
  if (values.length < 8) return null;
  const [day, workers, onTime, earned, crossings, inGoodTime, , toll] = values;
  return { day, workers, onTime, earned, crossings, inGoodTime, toll };
}

/** The crossings through the town in words, with the toll they paid, or
 *  '' on a day with none. */
function crossed({ crossings, inGoodTime, toll, earned }: Day): string {
  if (crossings === 0) return '';
  const said = `${inGoodTime} of ${crossings} ${crossings === 1 ? 'crossing' : 'crossings'} in good time`;
  return earned === 0 ? `${said}.` : `${said}: toll ${metres(toll)}.`;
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
  private went = element('p', { className: 'went' });
  private paid = element('p');
  private toll = element('p');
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
  ) {
    // No card for a day that ended before the page was opened: a town that
    // was kept comes back with its last day.
    this.day = readDay(sim.last_day())?.day ?? 0;

    // What the switch does, in words that are always there: a finger and
    // the keyboard see no tooltip.
    const about = element('p', {
      id: 'free-build-about',
      textContent: 'With free build on, roads cost nothing and a day pays nothing.',
    });
    this.toggle.setAttribute('role', 'switch');
    this.toggle.setAttribute('aria-describedby', about.id);
    this.toggle.addEventListener('click', () => this.setFree(!sim.free_build()));
    find('#budget').append(this.record, this.toggle, about);

    const close = element('button', { type: 'button', className: 'close', textContent: '×', ariaLabel: 'Close' });
    this.worst.addEventListener('click', () => this.junction && go(this.junction.x, this.junction.y));
    this.card.append(this.title, close, this.went, this.paid, this.toll, this.worst);
    // A press anywhere on the card puts it away: on its junction too, once
    // the camera is on its way there. A click with no press is the keyboard.
    this.card.addEventListener('click', (event) => this.putAway(event.detail === 0));
    this.refresh();
  }

  /** Brings the budget up to date, shows the card when a day has ended and
   *  puts it away when it has been there a while. */
  refresh() {
    const free = this.sim.free_build();
    const left = free ? 'Free build' : `${this.sim.budget()} m of road`;
    const day = readDay(this.sim.last_day());
    if (left !== this.glance.textContent) {
      const first = !this.glance.textContent;
      this.glance.textContent = left;
      this.toggle.ariaChecked = String(free);
      // The figure jumps when the crew spends, gets back or earns metres.
      // What the preview costs, or whether it is refused, may have changed
      // too. Not when the figure is first shown.
      if (!first) {
        if (!lessMotion.matches) this.glance.animate({ scale: ['1', '1.15', '1'] }, 350);
        this.changed();
      }
    }
    const record = day
      ? `Day ${day.day}: ${share(day, 'on time')} ${day.earned > 0 ? `Earned ${metres(day.earned)} of road.` : 'No pay: free build was on.'}`
      : 'The crew is paid in metres of road at midnight.';
    if (record !== this.record.textContent) this.record.textContent = record;
    if (day && day.day !== this.day) this.show(day);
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
  private show(day: Day) {
    this.day = day.day;
    this.title.textContent = `Day ${day.day} is done`;
    this.went.textContent = share(day, 'got in on time');
    this.paid.textContent = pay(day);
    // The gates' line, only on a day with crossings.
    this.toll.textContent = crossed(day);
    this.toll.hidden = this.toll.textContent === '';
    // The worst junction as the day turns, if drivers lost time at any.
    this.junction = readJunctions(this.sim.worst_junctions(1))[0] ?? null;
    this.worst.hidden = !this.junction;
    if (this.junction) {
      this.worst.textContent = `Worst junction: ${words(this.junction)}`;
      this.worst.ariaLabel = `${this.worst.textContent}. Show on the map`;
    }
    this.card.hidden = false;
    this.staysFor = CARD_STAYS;
    const toll = this.toll.hidden ? '' : ` ${this.toll.textContent}`;
    this.announce(`${this.title.textContent}. ${this.went.textContent} ${this.paid.textContent}${toll}`);
  }

  /** Puts the card away. After a press with the pointer the keys are the
   *  game's again. After one with the keyboard, `byKey`, the focus goes to
   *  the town's button, not nowhere. */
  private putAway(byKey = false) {
    const held = document.activeElement;
    if (held instanceof HTMLElement && this.card.contains(held)) {
      if (byKey) find('#stats-button').focus();
      else held.blur();
    }
    this.card.hidden = true;
  }

  setFree(on: boolean) {
    this.sim.set_free_build(on);
    this.announce(on ? 'Free build on: roads cost nothing' : 'Free build off: roads cost metres');
    this.refresh();
  }
}
