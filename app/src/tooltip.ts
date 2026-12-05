// One tooltip for every button of the tool bars. It names what the pointer
// is over, with its key, a line of what it is, and why it is locked if it
// is. It shows soon after the pointer or the keyboard comes to a button, at
// once when moving on from one tooltip to the next, and with a long press on
// a touch screen. It sits above the bar its button is in, so that it covers
// no other button of that bar, and the pointer passes through it.
//
// A button with a tooltip has `data-name`, and may have `data-key`,
// `data-stat` and `data-lock`.

/** How long the pointer or the focus rests on a button before its tooltip
 *  shows, ms. */
const SHOW_AFTER = 250;
/** For this long after a tooltip goes, the next shows at once, ms. */
const WARM_FOR = 300;
/** How long a tooltip stays after the pointer leaves its button, so that it
 *  does not flicker between two buttons, ms. */
const HIDE_AFTER = 80;
/** A finger held this long on a button shows its tooltip, ms, as long as
 *  it moves less than `SLOP`, px. */
const LONG_PRESS = 450;
const SLOP = 8;
/** How long a tooltip stays when it shows by itself, ms. */
const SHOWN_FOR = 2000;
/** Room between a button and its tooltip, and round the window, px. */
const SPACE = 8;

export class Tooltip {
  private shownFor: HTMLElement | null = null;
  private timer = 0;
  private warmUntil = 0;
  /** A finger that is down on a button. */
  private finger: { x: number; y: number; target: HTMLElement; held: boolean } | null = null;
  /** Whether the click that ends a long press is to be ignored. */
  private swallowClick = false;

  constructor(
    private tip: HTMLElement,
    roots: HTMLElement[],
  ) {
    for (const root of roots) {
      root.addEventListener('pointerover', (event) => {
        const target = targetOf(event.target);
        if (event.pointerType === 'touch' || !target) return;
        if (target === this.shownFor) clearTimeout(this.timer);
        else this.soon(target);
      });
      root.addEventListener('pointerout', (event) => {
        if (event.pointerType === 'touch' || !targetOf(event.target)) return;
        const to = event.relatedTarget as Node | null;
        if (to && targetOf(to) === targetOf(event.target)) return;
        this.later(() => this.hide(), HIDE_AFTER);
      });
      root.addEventListener('focusin', (event) => {
        const target = targetOf(event.target);
        if (target && (event.target as Element).matches(':focus-visible')) this.soon(target);
      });
      root.addEventListener('focusout', () => this.hide());
      root.addEventListener('pointerdown', (event) => this.press(event));
      root.addEventListener('pointermove', (event) => {
        const finger = this.finger;
        if (finger && Math.hypot(event.clientX - finger.x, event.clientY - finger.y) > SLOP) {
          this.finger = null;
          clearTimeout(this.timer);
        }
      });
      root.addEventListener('pointerup', () => this.lift());
      root.addEventListener('pointercancel', () => {
        this.finger = null;
        this.hide();
      });
      // A long press: no menu, and the button is not pressed.
      root.addEventListener('contextmenu', (event) => {
        if (targetOf(event.target)) event.preventDefault();
      });
      root.addEventListener(
        'click',
        (event) => {
          if (!this.swallowClick) return;
          this.swallowClick = false;
          event.preventDefault();
          event.stopPropagation();
        },
        true,
      );
    }
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') this.hide();
    });
    // Back to the map: the tooltip goes.
    document.addEventListener('pointerdown', (event) => {
      if (!roots.some((root) => root.contains(event.target as Node))) this.hide();
    });
  }

  /** Shows the tooltip of `target` for a moment, as when a key or a tap
   *  asks for something locked. */
  flash(target: HTMLElement) {
    this.show(target);
    this.later(() => this.hide(), SHOWN_FOR);
  }

  /** Shows the tooltip of `target` above it. */
  show(target: HTMLElement) {
    clearTimeout(this.timer);
    const { name = '', key, stat, lock } = target.dataset;
    const title = Object.assign(document.createElement('strong'), { textContent: name });
    const head = document.createElement('span');
    head.append(title);
    if (key) head.append(' ', Object.assign(document.createElement('kbd'), { textContent: key }));
    const lines: HTMLElement[] = [head];
    if (stat) lines.push(Object.assign(document.createElement('span'), { textContent: stat }));
    if (lock) lines.push(Object.assign(document.createElement('span'), { className: 'locked', textContent: lock }));
    this.tip.replaceChildren(...lines);
    if (!this.tip.matches(':popover-open')) this.tip.showPopover();
    this.shownFor = target;
    this.place(target);
  }

  hide() {
    clearTimeout(this.timer);
    if (!this.shownFor) return;
    this.shownFor = null;
    this.tip.hidePopover();
    this.warmUntil = performance.now() + WARM_FOR;
  }

  /** Shows the tooltip of `target` after a moment, or at once when one is
   *  showing or has just gone. */
  private soon(target: HTMLElement) {
    if (this.shownFor || performance.now() < this.warmUntil) this.show(target);
    else this.later(() => this.show(target), SHOW_AFTER);
  }

  private later(then: () => void, ms: number) {
    clearTimeout(this.timer);
    this.timer = window.setTimeout(then, ms);
  }

  private press(event: PointerEvent) {
    const target = targetOf(event.target);
    if (event.pointerType !== 'touch' || !target) return;
    this.swallowClick = false;
    const finger = { x: event.clientX, y: event.clientY, target, held: false };
    this.finger = finger;
    this.later(() => {
      finger.held = true;
      this.show(target);
    }, LONG_PRESS);
  }

  /** A finger lifts: after a long press the tooltip goes and the button is
   *  not pressed. A tap on a locked button says why it is locked. */
  private lift() {
    const finger = this.finger;
    this.finger = null;
    if (!finger) return;
    if (finger.held) {
      this.swallowClick = true;
      this.hide();
    } else {
      clearTimeout(this.timer);
      if (finger.target.dataset.lock) this.flash(finger.target);
    }
  }

  /** Centred on the button, above the bar it is in, and inside the window;
   *  below the bar if there is no room above. */
  private place(target: HTMLElement) {
    const button = target.getBoundingClientRect();
    const bar = (target.closest('.card') ?? target).getBoundingClientRect();
    const [width, height] = [this.tip.offsetWidth, this.tip.offsetHeight];
    const left = Math.min(Math.max(SPACE, button.left + button.width / 2 - width / 2), innerWidth - width - SPACE);
    const above = bar.top - height - SPACE;
    this.tip.style.left = `${left}px`;
    this.tip.style.top = `${above >= SPACE ? above : bar.bottom + SPACE}px`;
  }
}

/** The button with a tooltip that `node` is in, if any. */
function targetOf(node: EventTarget | null): HTMLElement | null {
  return node instanceof Element ? node.closest<HTMLElement>('[data-name]') : null;
}
