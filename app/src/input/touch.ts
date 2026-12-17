import { announce, find, setText } from '../dom';
import { bulldozeMode, ROAD_MODES } from '../tools/toolbar';
import { isInterchange } from '../tools/layouts';
import { choose, chosen, roadMode, type Tool } from '../tools/choices';
import type { Point, PointerInput } from './pointer';

interface RoadStart {
  point: Point;
  text: string;
  connected: boolean;
  wet: boolean;
}

/** Keep the same tools and undo history for fingers, mouse and keyboard. */
export function setupTouch(input: PointerInput, stepBack: () => void, singleRoad: () => boolean, drawing: () => boolean) {
  const touch = matchMedia('(pointer: coarse)');
  const short = matchMedia('(max-height: 600px)');
  const dock = find('#dock');
  const bar = find('#touch-edit');
  const aim = find('#aim');
  const marker = find('#aim-marker');
  const snap = find('#road-snap');
  const place = find<HTMLButtonElement>('#place');
  const options = find('#tool-options');
  const modes = find<HTMLSelectElement>('#touch-road-mode');
  for (const { name, value } of ROAD_MODES) modes.add(new Option(name, value));
  modes.onchange = () => choose('road-mode', { index: modes.selectedIndex });
  let current: Tool = 'look';

  function actionLabel() {
    if (current === 'copy') return 'Paste';
    if (current === 'bulldoze') return bulldozeMode().traffic ? 'Clear' : 'Remove';
    return current === 'junction' ? 'Apply' : 'Place';
  }

  function expand(open: boolean) {
    modes.hidden = current !== 'road' || !open;
    if (!modes.hidden) modes.value = roadMode();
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

  function setAim(on: boolean, point?: Point) {
    aim.ariaPressed = String(on);
    marker.hidden = place.hidden = !on;
    if (on) {
      expand(false);
      place.disabled = false;
      place.textContent = actionLabel();
      if (point) {
        marker.style.translate = `${point.x}px ${point.y}px`;
        input.setTarget(point);
      } else position();
      announce(`Drag the map under the target. Tap ${place.textContent} to confirm.`);
    } else {
      preview(undefined, false);
      input.setTarget(null);
    }
  }

  function select(tool: Tool, shortcut: boolean) {
    current = tool;
    if (!marker.hidden) setAim(false);
    bar.hidden = !touch.matches || tool === 'look' || tool === 'bus' || tool === 'copy';
    aim.hidden = tool === 'road' && ['upgrade', 'buslane'].includes(roadMode())
      || tool === 'layout' && isInterchange(chosen('layout'))
      || tool === 'bulldoze' && bulldozeMode().radius > 0 && !bulldozeMode().traffic;
    place.textContent = actionLabel();
    options.hidden = find('#options').hidden && find('#deck-tray').hidden;
    expand(bar.hidden || !short.matches);
    // A keyboard shortcut on a tablet still uses the regular road controls.
    if (!bar.hidden && !shortcut && singleRoad()) setAim(true);
  }

  aim.onclick = () => setAim(!!marker.hidden);
  place.onclick = () => {
    if (!input.target) return;
    input.confirm(input.target);
    // Keep the snapped start visible until the player aims at the other end.
    if (singleRoad() && !input.point && drawing()) {
      if (snap.textContent) setText(snap, 'Start set');
      setText(place, 'Build');
      place.disabled = true;
    } else if (!input.point && input.target) {
      input.aim(input.target);
    }
  };
  options.onclick = () => {
    if (!marker.hidden) setAim(false);
    const open = options.ariaExpanded !== 'true';
    expand(open);
    if (!open && singleRoad()) setAim(true);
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
  function stage(point: Point) {
    bar.hidden = false;
    if (current === 'copy') aim.hidden = options.hidden = true;
    setAim(true, point);
  }
  return { select, preview, stage };
}
