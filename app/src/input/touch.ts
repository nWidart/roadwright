import { announce, find } from '../dom';
import type { Tool } from '../tools/choices';
import type { PointerInput } from './pointer';

/** Keep the same tools and undo history for fingers, mouse and keyboard. */
export function setupTouch(input: PointerInput, stepBack: () => void) {
  const touch = matchMedia('(pointer: coarse)');
  const short = matchMedia('(max-height: 600px)');
  const dock = find('#dock');
  const bar = find('#touch-edit');
  const aim = find('#aim');
  const marker = find('#aim-marker');
  const place = find('#place');
  const options = find('#tool-options');
  const label: Partial<Record<Tool, string>> = { bulldoze: 'Remove', clear: 'Clear', junction: 'Apply' };
  let current: Tool = 'look';

  function expand(open: boolean) {
    options.ariaExpanded = String(open);
    dock.toggleAttribute('data-folded', !open);
  }

  function position() {
    if (marker.hidden) return;
    const top = find('#time').getBoundingClientRect().bottom;
    const bottom = dock.getBoundingClientRect().top;
    const point = { x: innerWidth / 2, y: (top + bottom) / 2 };
    marker.style.translate = `${point.x}px ${point.y}px`;
    input.setTarget(point);
  }

  function aimAtCentre(on: boolean) {
    aim.ariaPressed = String(on);
    marker.hidden = place.hidden = !on;
    if (on) {
      expand(false);
      position();
      announce(`Drag the map under the target. Tap ${place.textContent} to confirm.`);
    } else {
      input.setTarget(null);
    }
  }

  function select(tool: Tool) {
    current = tool;
    if (!marker.hidden) aimAtCentre(false);
    bar.hidden = !touch.matches || tool === 'look' || tool === 'bus' || tool === 'copy';
    place.textContent = label[tool] ?? 'Place';
    options.hidden = find('#options').hidden && find('#deck-tray').hidden;
    expand(bar.hidden || !short.matches);
  }

  aim.onclick = () => aimAtCentre(!!marker.hidden);
  place.onclick = () => {
    if (input.target) input.confirm(input.target);
  };
  options.onclick = () => {
    if (!marker.hidden) aimAtCentre(false);
    expand(options.ariaExpanded !== 'true');
  };
  find('#step-back').onclick = () => {
    stepBack();
    if (input.target) input.aim(input.target);
  };
  window.addEventListener('resize', position);
  short.addEventListener('change', () => {
    if (!bar.hidden && marker.hidden) expand(!short.matches);
  });
  touch.addEventListener('change', () => select(current));
  return select;
}
