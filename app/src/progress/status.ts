import { roadReport } from './road-report';
import { find, setText } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import type { Scene } from '../map/scene';
import { LostList, SHOWN, drawRings, listKey, readJunctions, type Junction } from '../map/lost-time';
import { sandboxDialog } from '../towns/sandbox';
import { queueReview } from './queue';
import { HistoryPanel } from './history-panel';

export function setupStatus(
  sim: Sim, scene: Scene, centreOn: (x: number, y: number) => void,
  keepInstead: HTMLDialogElement, letGoOfThanks: () => void, openLanes: (node: number) => void,
) {
  const { map, ringLayers, showOverlay } = scene;
  const overlays = find('#overlays');
  const overlayButton = find<HTMLButtonElement>('#overlay-button');
  const townChips = find('#town');
  const townWarning = find('#town-warning');
  const statsButton = find<HTMLButtonElement>('#stats-button');
  const stats = find('#stats');
  const clockDay = find('#clock-day');
  const clockTime = find('#clock-time');
  /** The clock, and the town in a few lines for the panel the glance at it
   *  opens. */
  let shownTown = '';

  function showClock(clock = sim.clock()) {
    const [day, time] = clock.split(', ');
    setText(clockDay, day);
    setText(clockTime, time);
  }

  function showStatus() {
    showClock();
    // The last thing the town says about itself is whether it is growing.
    const said = sim.town_status().split(' · ');
    // The glance has the people and how happy they are.
    const rest = said.slice(1, -1).filter((chip) => !chip.endsWith('% happy'));
    const chips = [...rest, `${sim.vehicle_count()} cars`];
    if (!sim.deck_enabled()) chips.push(said.at(-1)!);
    const text = chips.join('\n');
    if (text === shownTown) return;
    shownTown = text;
    townChips.replaceChildren(...chips.map((chip) => Object.assign(document.createElement('li'), { textContent: chip })));
    townWarning.textContent = said.at(-1)!;
  }

  /** The worst junctions, as last asked, and what the list of them says. */
  let worstJunctions: Junction[] = [];
  let shownLost = '';
  const lostList = new LostList(find('#lost-time'), ({ x, y }) => centreOn(x, y));
  /** Pixels per metre the rings were last drawn for, 0 to draw them again. */
  let ringZoom = 0;

  function showLostTime() {
    if (!stats.hidden) queue.current();
    worstJunctions = readJunctions(sim.worst_junctions(SHOWN));
    const key = listKey(worstJunctions);
    if (key === shownLost) return;
    shownLost = key;
    ringZoom = 0;
    lostList.show(worstJunctions);
  }

  function drawDelays() {
    if (ringZoom !== map.scale.x) {
      ringZoom = map.scale.x;
      drawRings(ringLayers, worstJunctions, 1 / ringZoom);
    }
  }

  const menu = find('#overlay-menu');
  const panel = find('#overlay-panel');
  menu.addEventListener('change', showOverlay);
  find('#overlay-off').onclick = event => {
    find<HTMLInputElement>('input[name=overlay][value=none]').click();
    if (event.detail === 0) overlayButton.focus();
  };
  overlayButton.addEventListener('click', () => openOverlays(overlayButton.ariaExpanded !== 'true'));

  function openOverlays(open: boolean) {
    if (!open && !menu.hidden && panel.contains(document.activeElement)) overlayButton.focus();
    menu.hidden = !open;
    panel.hidden = !open && find('#overlay-key').hidden;
    overlays.toggleAttribute('data-open', open);
    overlayButton.ariaExpanded = String(open);
  }

  /** The glance at the town, the panel it opens and the list beside it. */
  const townCards = find('#left');
  function locate(x: number, y: number, node?: number) {
    closePanels();
    centreOn(x, y);
    if (node !== undefined) openLanes(node);
    else find<HTMLInputElement>('input[name=overlay][value=traffic]').click();
  }
  const queue = queueReview(sim, locate);
  const roads = sim.generated_play() ? roadReport(sim, () => openStats(true), locate) : null;
  const townHistory = new HistoryPanel(sim, showClock, () => {
    openStats(false);
    openOverlays(true);
    overlayButton.focus();
  });
  statsButton.addEventListener('click', () => openStats(statsButton.ariaExpanded !== 'true'));

  /** Opens or closes the town's numbers. Closing them gives the focus they
   *  had back to the button. */
  function openStats(open: boolean) {
    if (!open && stats.contains(document.activeElement)) statsButton.focus();
    stats.hidden = !open;
    if (open) queue.show();
    else townHistory.show(false);
    statsButton.ariaExpanded = String(open);
  }

  function reviewTraffic() {
    openStats(true);
    if (queue.current()) {
      const review = find('#queue-review');
      review.querySelector('button')?.focus({ preventScroll: true });
      review.scrollIntoView({ block: 'nearest' });
    } else {
      closePanels();
      const worst = worstJunctions[0];
      if (worst) centreOn(worst.x, worst.y);
      find<HTMLInputElement>('input[name=overlay][value=congestion]').click();
    }
  }

  // A press anywhere else closes what is open.
  document.addEventListener('pointerdown', (event) => {
    const target = event.target as Node;
    if ((target instanceof Element && target.closest('dialog.stats-window')) || keepInstead.contains(target) || sandboxDialog.contains(target)) return;
    letGoOfThanks();
    // Keep the choices handy while moving the map or changing speed.
    if (!overlayButton.contains(target) && !panel.contains(target) &&
        !(target instanceof HTMLCanvasElement) && !find('#time').contains(target)) openOverlays(false);
    // The clock is left out, so the numbers can stay open while paused.
    if (!townCards.contains(target) && !find('#time').contains(target)) openStats(false);
  });

  /** Closes the overlays or the town's numbers, if open, for the Escape key.
   *  Returns whether there was one to close. */
  function closePopup(): boolean {
    if (overlays.hasAttribute('data-open')) openOverlays(false);
    else if (!stats.hidden) openStats(false);
    else return false;
    return true;
  }

  function closePanels() {
    openStats(false);
    openOverlays(false);
  }

  return {
    roads, reviewTraffic, showStatus, showLostTime, drawDelays, townHistory, closePopup, closePanels,
    get worstJunctions() { return worstJunctions; },
  };
}
