import { desktop } from '../desktop';
import { announce, find } from '../dom';
import { binding } from '../settings';
import type { Action } from '../keys';
import type { ToolContext } from './context';

export function setupRoadControls(
  context: ToolContext, clickByClick: () => boolean, oneWayChosen: () => boolean,
) {
  const { sim, input, showPreview } = context;
  const snapButton = find<HTMLButtonElement>('#snap');
  const flipButton = find<HTMLButtonElement>('#flip');
  const slipLaneButton = find<HTMLButtonElement>('#slip-lane');
  /** What the slip lane button says it does, on or off. */
  const slipLaneStat = (on: boolean) =>
    on
      ? 'On: a slip road gets a lane beside it, to slow down or speed up in'
      : 'Off: a slip road leaves straight from the kerb lane, or joins straight into it';
  slipLaneButton.dataset.stat = slipLaneStat(true);
  const curveChoices = find('#road-curves').querySelectorAll('input');
  const holdTools = find('#hold-tools');
  const holdButton = find<HTMLButtonElement>('#hold');
  const holdRadius = find('#hold-radius');
  const holdLess = find<HTMLButtonElement>('#hold-less');
  const holdMore = find<HTMLButtonElement>('#hold-more');
  let snapping = true;
  /** What the flip button shows: see `showFlip`. Not offered, as the page
   *  loads. */
  let shownFlip = 'false false false';
  /** Whether a slip road gets a lane beside it. */
  let slipLane = true;
  /** The radius the hold button shows: see `showHold`. None yet, as the
   *  page loads. */
  let shownHold = -1;

  /** Alt turns snapping off for as long as it is held, or on if it is off. */
  function assisted(): boolean {
    return snapping !== input.held.alt;
  }

  function setSnapping(on: boolean) {
    snapping = on;
    snapButton.setAttribute('aria-pressed', String(on));
    showPreview();
  }

  /** Whether the road tool is drawing a kind of road that can be flipped: a
   *  one-way road, one at a time. Only such a road can be a slip road, so
   *  the choice of a lane beside one is offered with it. */
  function flips(): boolean {
    return clickByClick() && oneWayChosen();
  }

  /** Shows the flip and slip lane buttons for a one-way road, and on the
   *  flip button whether the road is flipped and whether that can still
   *  change. The flip goes off by itself when the road is finished, so this
   *  is called with each preview. Returns whether the road is flipped, and
   *  whether the player is free to flip it. */
  function showFlip(): { on: boolean; free: boolean } {
    const offered = flips();
    const on = offered && sim.road_flipped();
    const free = offered && sim.road_can_flip();
    const key = `${offered} ${on} ${free}`;
    if (key !== shownFlip) {
      shownFlip = key;
      flipButton.hidden = !offered;
      slipLaneButton.hidden = !offered;
      flipButton.setAttribute('aria-pressed', String(on));
      flipButton.setAttribute('aria-disabled', String(!free));
      flipButton.dataset.stat = !free
        ? 'A road keeps its way once a piece of it is built'
        : on
          ? 'On: traffic runs from the pointer to where the road started'
          : 'Off: traffic runs from where the road started to the pointer';
    }
    return { on, free };
  }

  /** Turns the traffic of the one-way road being drawn round, if no piece
   *  of it is built yet. */
  function flipRoad() {
    if (!flips() || !sim.road_can_flip()) return;
    sim.set_road_flipped(!sim.road_flipped());
    announce(sim.road_flipped() ? 'Flipped: traffic runs from the pointer' : 'Traffic runs to the pointer');
    showPreview();
  }

  function setSlipLane(on: boolean) {
    slipLane = on;
    sim.set_slip_lane(on);
    slipLaneButton.setAttribute('aria-pressed', String(on));
    slipLaneButton.dataset.stat = slipLaneStat(on);
    showPreview();
  }

  /** The radius held, as the page says it. */
  function heldRadius(): string {
    return `${Math.round(sim.road_hold())} m`;
  }

  /** Shows the hold button while single roads are drawn. While a radius is
   *  held, the button says it, and the buttons beside it make it smaller and
   *  larger. Returns the radius held, m, or 0 with none. */
  function showHold(): number {
    const radius = sim.road_hold();
    if (radius !== shownHold) {
      shownHold = radius;
      const on = radius > 0;
      holdButton.setAttribute('aria-pressed', String(on));
      for (const choice of curveChoices) choice.disabled = on;
      holdRadius.hidden = holdLess.hidden = holdMore.hidden = !on;
      holdRadius.textContent = heldRadius();
      holdButton.dataset.stat = on
        ? `On: a curve has a radius of ${heldRadius()}. The pointer picks its side and how far round it goes`
        : 'Off: a curve goes through the pointer';
    }
    return radius;
  }

  /** Holds the radius of the curve in the preview, or else the radius held
   *  last, or lets go of it. */
  function setHold(on: boolean) {
    if (!clickByClick()) return;
    // With the pointer off the map, no preview is in front of the player.
    sim.set_road_hold(on, input.point !== null);
    announce(on ? `Radius held at ${heldRadius()}` : 'Radius not held');
    showPreview();
  }

  /** Makes the radius held one step larger, or smaller. */
  function stepHold(up: boolean) {
    if (!clickByClick() || sim.road_hold() === 0) return;
    sim.step_road_hold(up);
    announce(`Radius ${heldRadius()}`);
    showPreview();
  }

  snapButton.addEventListener('click', () => setSnapping(!snapping));
  flipButton.addEventListener('click', flipRoad);
  slipLaneButton.addEventListener('click', () => setSlipLane(!slipLane));
  holdButton.addEventListener('click', () => setHold(sim.road_hold() === 0));
  holdLess.addEventListener('click', () => stepHold(false));
  holdMore.addEventListener('click', () => stepHold(true));

  function shortcut(action: Action | undefined) {
    if (action === 'snap') {
      setSnapping(!snapping);
    } else if (action === 'flip') {
      flipRoad();
    } else if (action === 'slip' && flips()) {
      setSlipLane(!slipLane);
      announce(slipLane ? 'Slip lane on' : 'Slip lane off');
    } else if (action === 'hold') {
      setHold(sim.road_hold() === 0);
    } else if (action === 'smaller' || action === 'larger') {
      stepHold(action === 'larger');
    }
  }

  /** Update the buttons and the matching part of the help line together. */
  function refresh() {
    const snap = snapping ? `On · Hold ${binding('unsnap')} to turn off snapping` : 'Off';
    if (snapButton.dataset.stat !== snap) snapButton.dataset.stat = snap;
    const flip = showFlip();
    const holding = showHold() > 0;
    const extra = [];
    if (flip.free) extra.push(`${binding('flip')}: flip the way its traffic runs.`);
    if (flips()) extra.push(`${binding('slip')}: slip road with a lane beside it, or with none.`);
    const offerHold = clickByClick() && (!desktop.matches || holding || sim.road_drawing());
    holdTools.hidden = !offerHold;
    if (offerHold) {
      extra.push(holding
        ? `${binding('hold')}: let go of the radius. ${binding('smaller')} ${binding('larger')}: smaller, larger.`
        : `${binding('hold')}: hold the radius of a curve.`);
    }
    return { flipped: flip.on, extra };
  }

  return { assisted, shortcut, refresh };
}
