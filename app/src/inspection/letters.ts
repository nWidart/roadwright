// Letters from residents on the screen. A pin stands on the map for each
// open letter, at the home, workplace or slow stretch of road: an
// envelope the same size at every zoom, with its tip on the place. The
// town at a glance counts the letters, and a press on the count goes to
// the next one in turn. An answered letter leaves a heart at its writer's
// home for a day. The rules are in the sim.
//
// The pins are part of the page, over the map and under the controls, as
// the labels of new roads are, so that the keyboard can reach them. The
// pointer goes through them to the map: the map asks `at` what is under
// it. So a drag that starts on a pin still moves the map, and a tool that
// builds takes no notice of a pin.
import { capital, element, find, lessMotion } from '../dom';
import { floats_per_letter, floats_per_thanks, letter_pays, letter_quick_drives, type Sim } from '../pkg/sim_wasm.js';
import { dollars } from '../progress/pay';

/** A thank-you fades out over the last 1 / this of its day. */
const FADE = 5;
/** How long what an answer paid shows over its heart, ms. */
const PAID_SHOWS = 3200;
/** How far the box of a pin and of a heart reach from the tip, px: half
 *  across, and up. A little more than is drawn, for a finger. */
const PIN = { half: 21, up: 46 };
const HEART = { half: 17, up: 38 };

/** The envelope of a pin: its hard shadow, the paper with a tail down to
 *  the place, the flap and a seal. */
const ENVELOPE =
  '<svg viewBox="0 0 36 43" width="36" height="43" aria-hidden="true">' +
  '<path class="shade" d="M4 5h28a3 3 0 0 1 3 3v20a3 3 0 0 1-3 3h-8.5L18 43l-5.5-12H4a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3z"/>' +
  '<path class="paper" d="M4 3h28a3 3 0 0 1 3 3v20a3 3 0 0 1-3 3h-8.5L18 40l-5.5-11H4a3 3 0 0 1-3-3V6a3 3 0 0 1 3-3z"/>' +
  '<path d="M3 6.5 18 17.5 33 6.5"/>' +
  '<circle class="seal" cx="18" cy="18" r="4"/>' +
  '</svg>';
/** The heart of a thank-you, in a round of paper with a tail. */
const HEART_MARK =
  '<svg viewBox="0 0 28 35" width="28" height="35" aria-hidden="true">' +
  '<path class="shade" d="M14 3a12 12 0 0 1 5.4 22.7L14 35l-5.4-9.3A12 12 0 0 1 14 3z"/>' +
  '<path class="paper" d="M14 1a12 12 0 0 1 5.4 22.7L14 32l-5.4-8.3A12 12 0 0 1 14 1z"/>' +
  '<path class="heart" d="M14 19.5s-6-3.7-6-7.9a3.3 3.3 0 0 1 6-1.8 3.3 3.3 0 0 1 6 1.8c0 4.2-6 7.9-6 7.9z"/>' +
  '</svg>';
/** The envelope beside the count. */
const SMALL_ENVELOPE =
  '<svg viewBox="0 0 20 16" width="18" height="14" aria-hidden="true"><rect x="1.5" y="1.5" width="17" height="13" rx="2.5"/><path d="M2.5 3.5 10 9l7.5-5.5"/></svg>';

/** An open letter, as `Sim.letters` and `Sim.letter_notes` give it. */
export interface Letter {
  /** The same for as long as the letter is open. */
  key: string;
  /** The letter in its writer's words, led by their name. */
  said: string;
  /** For a blocked commute, show home as well as the pin at work. */
  home?: { x: number; y: number };
  /** Where its pin stands on the map, m. */
  x: number;
  y: number;
  /** How many of the writer's drives to work, running up to the latest,
   *  were quick. */
  quick: number;
  /** Whether the wait to pull out of their drive is what holds them up. */
  atTheDrive: boolean;
}

/** The thanks for an answered letter, as `Sim.thanks` gives them. */
interface Thanks {
  key: string;
  said: string;
  /** The middle of the writer's home on the map, m. */
  x: number;
  y: number;
  /** The money the answer paid, in dollars. */
  paid: number;
  /** How much of its day is left, from 1 to 0. */
  left: number;
}

/** Something of the letters at a place in the window: what it says, and
 *  which letter it is by its place in the list, or -1 for a thank-you. */
export interface Found {
  key: string;
  said: string;
  pin: number;
  /** Where its tip is in the window, px. */
  x: number;
  y: number;
}

function readLetters(sim: Sim): Letter[] {
  const each = floats_per_letter();
  const values = sim.letters();
  return sim.letter_notes().map((said, place) => {
    const [hx, hy, , , x, y, , times, seconds, , quick, , atTheDrive, blocked] = values.subarray(place * each);
    // Who wrote it and the drive it was written after: a home can be
    // moved by a road made wider, and how many share the road changes.
    const key = times === 0 ? said : [said.split(':')[0], times, seconds].join('|');
    const home = blocked ? { x: hx, y: hy } : undefined;
    return { key, said, home, x, y, quick, atTheDrive: atTheDrive === 1 };
  });
}

function readThanks(sim: Sim): Thanks[] {
  const each = floats_per_thanks();
  const values = sim.thanks();
  return sim.thanks_notes().map((said, place) => {
    const [x, y, paid, left] = values.subarray(place * each);
    return { key: said, said, x, y, paid, left };
  });
}

/** The pins, the hearts and the count. */
export class Letters {
  private letters: Letter[] = [];
  private thanks: Thanks[] = [];
  /** The pin of each letter and the heart of each thank-you, by key. */
  private marks = new Map<string, HTMLElement>();
  /** Whether the letters have been looked at before. What the first look
   *  finds is not news: a kept town comes back with its letters. */
  private looked = false;
  /** The key of the letter picked. */
  private pickedKey: string | null = null;
  /** Where each mark was last put, as its `translate`. */
  private places = new WeakMap<HTMLElement, string>();
  /** What the marks said and where they stood on the map at the last
   *  refresh. */
  private noted = '';
  private layer = find('#letter-pins');
  private count = find<HTMLButtonElement>('#letters-button');
  private countText = element('span');
  private glance = find<HTMLButtonElement>('#stats-button');

  constructor(
    private sim: Sim,
    /** Where a place on the map is in the window, px. */
    private toWindow: (x: number, y: number, box: typeof PIN) => { x: number; y: number },
    /** Picks the letter at a place in the list for the inspector. With
     *  `go`, the camera moves to its pin first. */
    private choose: (place: number, go: boolean) => void,
    /** Moves the camera to a place on the map. */
    private go: (x: number, y: number) => void,
    /** Tells the player a piece of news that happened at a place on the map. */
    private tell: (said: string, news: 'letter' | 'thanks', x: number, y: number) => void,
    /** Called when the note may have something else to say: the keyboard
     *  comes to a pin or a heart or leaves it, one of them goes, or one
     *  says something else or stands elsewhere. */
    private changed: () => void,
  ) {
    this.count.innerHTML = SMALL_ENVELOPE;
    this.count.append(this.countText);
    this.count.addEventListener('click', () => this.letters.length > 0 && this.choose(this.next(), true));
  }

  /** The letter picked, if it is still open. */
  get picked(): Letter | null {
    return this.letters.find((letter) => letter.key === this.pickedKey) ?? null;
  }

  /** Whether a letter was picked that is open no more: answered, or gone. */
  get pickedWent(): boolean {
    return this.pickedKey !== null && this.picked === null;
  }

  /** Picks the letter at `place` in the list for the inspector. Returns
   *  whether it is still open. */
  pick(place: number): boolean {
    const open = this.sim.pick_letter(place);
    this.pickedKey = open ? this.letters[place].key : null;
    this.press();
    return open;
  }

  unpick() {
    this.pickedKey = null;
    this.press();
  }

  /** What the inspector says of a letter, above what it says of its writer. */
  lines({ said, quick, atTheDrive }: Letter, help: string): string[] {
    const words = said.slice(said.indexOf(': ') + 2);
    const quote = `“${capital(words)}”`;
    if (help) return [quote, help];
    const needed = letter_quick_drives();
    const pays = this.sim.free_build() ? '' : ` and pay ${dollars(letter_pays())}`;
    return [
      quote,
      atTheDrive ? 'The pin is where they wait to pull out of their drive.' : 'The pin is where they lose the most time.',
      this.sim.generated_play()
        ? `${quick} of ${needed} reliable trips to work. Drive, walk or ride. Leave by shift start and arrive on time within twice the reference time. Missed service breaks the run. ${needed} in a row answer the letter${pays}.`
        : `${quick} of ${needed} quick drives to work. ${needed} in a row answer the letter${pays}.`,
    ];
  }

  /** Reads the letters and the thanks again: a pin for each letter, a
   *  heart for each thank-you, the count, and the news told once. */
  refresh() {
    this.letters = readLetters(this.sim);
    this.thanks = readThanks(this.sim);
    const all = [...this.letters, ...this.thanks];
    const now = new Set(all.map(({ key }) => key));
    const letters = this.letters.length;
    // The keyboard does not stay on what goes: a pin, a heart, or the
    // count when the last letter does.
    let lost = letters === 0 && document.activeElement === this.count;
    for (const [key, mark] of this.marks) {
      if (now.has(key)) continue;
      lost ||= document.activeElement === mark;
      mark.remove();
      this.marks.delete(key);
    }
    // What has no pin or heart yet is news, but for the first look.
    const fresh = (key: string) => this.looked && !this.marks.has(key);
    let jumps = false;
    for (const letter of this.letters) {
      const news = fresh(letter.key);
      const pin = this.marks.get(letter.key) ?? this.pin(letter.key, news);
      if (pin.ariaLabel !== letter.said) pin.ariaLabel = letter.said;
      if (!news) continue;
      jumps = true;
      this.tell(letter.said, 'letter', letter.x, letter.y);
    }
    for (const thanks of this.thanks) {
      const news = fresh(thanks.key);
      const heart = this.marks.get(thanks.key) ?? this.heart(thanks, news);
      // No fade for a player who asked for less motion: there, then gone.
      heart.style.opacity = lessMotion.matches ? '1' : String(Math.min(1, thanks.left * FADE));
      if (!news) continue;
      const paid = thanks.paid > 0 ? ` ${dollars(thanks.paid)} paid.` : '';
      this.tell(thanks.said + paid, 'thanks', thanks.x, thanks.y);
    }
    this.looked = true;
    this.press();

    this.count.hidden = letters === 0;
    if (lost) (letters === 0 ? this.glance : this.count).focus();
    const words = `${letters} ${letters === 1 ? 'letter' : 'letters'}`;
    if (this.countText.textContent !== words) {
      this.countText.textContent = words;
      this.count.ariaLabel = `${words} from ${letters === 1 ? 'a resident' : 'residents'}: show the next on the map`;
    }
    // The count jumps for a new letter, as the budget does when it changes.
    if (jumps && !lessMotion.matches) this.count.animate({ scale: ['1', '1.2', '1'] }, 350);

    // A new mark is on its place before it is first painted.
    this.place();
    const noted = all.map(({ said, x, y }) => `${said}\n${x},${y}`).join('\n');
    if (noted !== this.noted) this.changed();
    this.noted = noted;
  }

  /** Keeps each pin and each heart over its place as the map moves. */
  place() {
    for (const { key, x, y } of this.all()) {
      const mark = this.marks.get(key)!;
      const to = `${Math.round(x)}px ${Math.round(y)}px`;
      // The page is not asked to lay out again what has not moved.
      if (this.places.get(mark) === to) continue;
      this.places.set(mark, to);
      mark.style.translate = to;
    }
  }

  /** The pin or the heart at `x`, `y` in the window, the newest first, as
   *  they are drawn. */
  at(x: number, y: number): Found | null {
    const under = (found: Found, box: { half: number; up: number }) =>
      Math.abs(x - found.x) <= box.half && y <= found.y + 2 && y >= found.y - box.up;
    const all = [...this.all()].reverse();
    return all.find((found) => under(found, found.pin < 0 ? HEART : PIN)) ?? null;
  }

  /** The pin or the heart that the keyboard is on. */
  focused(): Found | null {
    const on = document.activeElement;
    if (on?.parentElement !== this.layer) return null;
    return [...this.all()].find(({ key }) => this.marks.get(key) === on) ?? null;
  }

  /** The pin or the heart with `key`, if it is still there. */
  byKey(key: string | null): Found | null {
    return [...this.all()].find((found) => found.key === key) ?? null;
  }

  /** Marks the pin under the pointer, `found`, as such: the page shows a
   *  hand over the map for it. */
  hover(found: Found | null) {
    for (const [place, { key }] of this.letters.entries()) {
      this.marks.get(key)!.toggleAttribute('data-hover', found?.pin === place);
    }
  }

  /** Every pin and heart, with where it is in the window. */
  private *all(): Generator<Found> {
    for (const [place, { key, said, x, y }] of this.letters.entries()) yield { key, said, pin: place, ...this.toWindow(x, y, PIN) };
    for (const { key, said, x, y } of this.thanks) yield { key, said, pin: -1, ...this.toWindow(x, y, HEART) };
  }

  /** The letter after the one picked, or the oldest. */
  private next(): number {
    const picked = this.letters.findIndex((letter) => letter.key === this.pickedKey);
    return (picked + 1) % this.letters.length;
  }

  /** Shows which pin is that of the letter picked. */
  private press() {
    for (const { key } of this.letters) {
      this.marks.get(key)?.setAttribute('aria-pressed', String(key === this.pickedKey));
    }
  }

  /** Brings the camera to the pin or the heart with `key`, at `x`, `y` on
   *  the map, if not all of it can be seen: a corner of it is off the
   *  window, or under a card. */
  bring({ key, x, y }: { key: string; x: number; y: number }) {
    const mark = this.marks.get(key);
    if (!mark) return;
    this.place();
    const box = mark.getBoundingClientRect();
    const onMap = (x: number, y: number) => document.elementFromPoint(x, y) instanceof HTMLCanvasElement;
    const seen = [box.left, box.right - 1].every((x) => onMap(x, box.top) && onMap(x, box.bottom - 1));
    if (!seen) this.go(x, y);
  }

  /** The keyboard came to a pin or a heart: it is brought into view, and
   *  the note says its line. */
  private show(mark: { key: string; x: number; y: number }) {
    this.bring(mark);
    this.changed();
  }

  /** A new pin for the letter with `key`. It pops up if the letter is news. */
  private pin(key: string, fresh: boolean): HTMLElement {
    const pin = element('button', { type: 'button', className: 'letter-pin', innerHTML: ENVELOPE });
    pin.toggleAttribute('data-new', fresh);
    const place = () => this.letters.findIndex((letter) => letter.key === key);
    // From the keyboard: the pointer goes through to the map.
    pin.addEventListener('click', () => this.choose(place(), false));
    pin.addEventListener('focus', () => {
      const letter = this.letters[place()];
      if (letter) this.show(letter);
    });
    pin.addEventListener('blur', this.changed);
    // In the order of the list, which is the order the keyboard goes in.
    const before = [...this.layer.children].find((mark) => !mark.matches('.letter-pin'));
    this.layer.insertBefore(pin, before ?? null);
    this.marks.set(key, pin);
    return pin;
  }

  /** A new heart for a thank-you. If it is news, it pops up, and what it
   *  paid rises from it: for a player who asked for less motion, it stands
   *  over the heart as long instead. */
  private heart(thanks: Thanks, fresh: boolean): HTMLElement {
    const { key, said, paid } = thanks;
    const heart = element('span', { className: 'letter-thanks', tabIndex: 0, innerHTML: HEART_MARK, ariaLabel: said });
    heart.setAttribute('role', 'img');
    heart.toggleAttribute('data-new', fresh);
    if (fresh && paid > 0) {
      const tag = element('span', { className: 'paid', textContent: `+${dollars(paid)}`, ariaHidden: 'true' });
      heart.append(tag);
      const rise = lessMotion.matches ? [] : [{ opacity: 1, offset: 0.6 }, { opacity: 0, translate: '-50% -34px' }];
      tag.animate(rise, { duration: PAID_SHOWS, easing: 'ease-out' }).finished.then(() => tag.remove());
    }
    heart.addEventListener('focus', () => this.show(thanks));
    heart.addEventListener('blur', this.changed);
    this.layer.append(heart);
    this.marks.set(key, heart);
    return heart;
  }
}
