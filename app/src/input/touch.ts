import { announce, find, setText } from '../dom';
import { bulldozeMode } from '../tools/toolbar';
import type { Tool } from '../tools/choices';
import type { Point, PointerInput } from './pointer';

interface RoadStart {
  point: Point;
  text: string;
  connected: boolean;
  wet: boolean;
}

/** Keep the same tools and undo history for fingers, mouse and keyboard. */
export function setupTouch(input: PointerInput, stepBack: () => void, singleRoad: () => boolean) {
  const touch = matchMedia('(pointer: coarse)');
  const short = matchMedia('(max-height: 600px)');
  const dock = find('#dock');
  const bar = find('#touch-edit');
  const aim = find('#aim');
  const marker = find('#aim-marker');
  const snap = find('#road-snap');
  const place = find<HTMLButtonElement>('#place');
  const options = find('#tool-options');
  let current: Tool = 'look';

  function actionLabel() {
    if (current === 'bulldoze') return bulldozeMode().traffic ? 'Clear' : 'Remove';
    return current === 'junction' ? 'Apply' : 'Place';
  }

  function expand(open: boolean) {
    options.ariaExpanded = String(open);
    dock.toggleAttribute('data-folded', !open);
  }

  function position() {
    if (marker.hidden) return;
    const top = Math.max(find('#time').getBoundingClientRect().bottom,
      find('#mission-card').getBoundingClientRect().bottom);
    const bottom = dock.getBoundingClientRect().top;
    const point = { x: innerWidth / 2, y: (top + bottom) / 2 };
    marker.style.translate = `${point.x}px ${point.y}px`;
    input.setTarget(point);
  }

  function preview(start: RoadStart | void, drawing: boolean) {
    if (!input.target) return;
    const point = start ? start.point : input.target;
    marker.style.translate = `${point.x}px ${point.y}px`;
    marker.toggleAttribute('data-connected', !!start && start.connected);
    marker.toggleAttribute('data-blocked', !!start && start.wet);
    setText(snap, start ? start.text : '');
    setText(place, start ? 'Start' : drawing ? 'Build' : actionLabel());
    place.disabled = !!start && start.wet;
  }

  function aimAtCentre(on: boolean) {
    aim.ariaPressed = String(on);
    marker.hidden = place.hidden = !on;
    if (on) {
      expand(false);
      position();
      announce(`Drag the map under the target. Tap ${place.textContent} to confirm.`);
    } else {
      preview(undefined, false);
      input.setTarget(null);
    }
  }

  function select(tool: Tool, shortcut: boolean) {
    current = tool;
    if (!marker.hidden) aimAtCentre(false);
    bar.hidden = !touch.matches || tool === 'look' || tool === 'bus' || tool === 'copy';
    place.textContent = actionLabel();
    options.hidden = find('#options').hidden && find('#deck-tray').hidden;
    expand(bar.hidden || !short.matches);
    // A keyboard shortcut on a tablet still uses the regular road controls.
    if (!bar.hidden && !shortcut && singleRoad()) aimAtCentre(true);
  }

  aim.onclick = () => aimAtCentre(!!marker.hidden);
  place.onclick = () => {
    if (!input.target) return;
    input.confirm(input.target);
    // Keep the snapped start visible until the player aims at the other end.
    if (singleRoad() && !input.point) {
      if (snap.textContent) setText(snap, 'Start set');
      setText(place, 'Build');
      place.disabled = true;
    }
  };
  options.onclick = () => {
    if (!marker.hidden) aimAtCentre(false);
    const open = options.ariaExpanded !== 'true';
    expand(open);
    if (!open && singleRoad()) aimAtCentre(true);
  };
  find('#step-back').onclick = () => {
    stepBack();
    if (input.target) input.aim(input.target);
  };
  window.addEventListener('resize', position);
  short.addEventListener('change', () => {
    if (!bar.hidden && marker.hidden) expand(!short.matches);
  });
  touch.addEventListener('change', () => select(current, true));
  return { select, preview };
}
