import { find } from '../dom';
import { actionFor, shortcutKey } from '../keys';
import { keys } from '../settings';
import { choices, choose } from '../tools/choices';
import type { Editor } from '../tools/editor';
import type { DevConsole } from '../dev-console';
import type { setupPlayback } from '../playback';
import type { View } from '../map/camera';

/** Map pan directions, also used to aim the keyboard cursor. */
const PAN: Record<string, [number, number]> = {
  up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0],
};
/** How fast the held keys move the map, pixels a second. */
const PAN_SPEED = 700;

export function setupKeyboard(
  editor: Editor, view: View, closePopup: () => boolean,
  playback: ReturnType<typeof setupPlayback>, devConsole: DevConsole,
) {
  const { input, showPreview, setTool, tooltip, stepBack, undo, redo } = editor;
  const { stopInspecting, notes } = editor.inspection;
  const { levelUpModal } = editor.deck;
  const { track } = input;
  const tilesButton = find<HTMLButtonElement>('#tiles-button');
  const panning = new Map<string, [number, number]>();
  const holds = new Map<string, 'shift' | 'alt'>();
  function stopPanning() {
    panning.clear();
    holds.clear();
    input.held.space = null;
    input.held.shift = input.held.alt = false;
  }

  /** Moves the map by the keys held, for a frame `seconds` long. */
  function panByKeys(seconds: number) {
    let x = 0;
    let y = 0;
    for (const [dx, dy] of panning.values()) {
      x += dx;
      y += dy;
    }
    const length = Math.hypot(x, y);
    if (length === 0) return;
    const speed = input.held.shift ? PAN_SPEED * 2 : PAN_SPEED;
    const step = (speed * seconds) / length;
    view.panCamera(-x * step, -y * step);
    notes.holdThanks(null);
    // A road being drawn follows the pointer onto the ground now under it,
    // and the note follows the pin that the keyboard is on.
    showPreview();
  }

  // A mouse click can leave focus on a toolbar button, even after its
  // dialog closes. Tab and keyboard navigation restore native activation.
  let clicked: Element | null = null;
  document.addEventListener('pointerdown', event => {
    if (event.target instanceof Element && !event.target.closest('dialog')) {
      clicked = event.target.closest('button, input') ?? event.target.closest('label')?.control ?? null;
    }
  }, true);

  window.addEventListener('keydown', (event) => {
    track(event);
    // A dialog keeps its keys to itself.
    if (levelUpModal.open && event.key === 'Escape') {
      event.preventDefault();
      levelUpModal.close();
      return;
    }
    if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]:not(#phases.docked)')) return;
    const target = event.target;
    if (target instanceof HTMLElement && (target.isContentEditable ||
      target.closest('select, textarea, input:not([type=radio]):not([type=checkbox])'))) return;
    const key = event.key;
    if (key === 'Tab' || key === 'Enter' || key.startsWith('Arrow')) clicked = null;
    if ((key === ' ' || key === 'Enter' || key.startsWith('Arrow')) && target instanceof Element &&
      target !== clicked && target.closest('button, input, #phases summary')) return;
    const shortcut = shortcutKey(event);
    const action = actionFor(keys, shortcut);
    const lights = editor.junctions.lights;
    if (lights.docked && (key === 'Escape' || action === 'stepBack')) {
      event.preventDefault();
      lights.close(true);
      return;
    }
    if (lights.docked && target instanceof Element && target.closest('#phases')) {
      if (action === 'zoomIn' || action === 'zoomOut') {
        event.preventDefault();
        const point = { x: innerWidth / 2, y: innerHeight / 2 };
        view.moveCamera(point, point, view.zoom() * (action === 'zoomIn' ? 1.25 : 0.8));
        return;
      }
      if (!action || !(action in PAN || action === 'pause')) return;
    }
    // Wait for release so a Space-drag never changes playback.
    if (shortcut === 'Space' && (!action || action === 'pause')) {
      event.preventDefault();
      if (!event.repeat) input.held.space = 'pending';
      return;
    }
    if (!action) return;
    if (action === 'turnLeft' || action === 'turnRight' || action === 'turnLeftAlt' || action === 'turnRightAlt') {
      event.preventDefault();
      if (!input.press && !event.repeat) view.turn(action.startsWith('turnLeft') ? -1 : 1);
      return;
    }
    if (document.body.hasAttribute('data-watch')) {
      if (action === 'stepBack' || (action === 'watch' && !event.repeat)) {
        event.preventDefault();
        document.body.removeAttribute('data-watch');
      }
      return;
    }
    if (action === 'watch' && !event.repeat) {
      event.preventDefault();
      closePopup();
      setTool('look');
      stopInspecting();
      stopPanning();
      tooltip.hide();
      document.body.setAttribute('data-watch', '');
      return;
    }
    if (action === 'console') {
      event.preventDefault();
      stopPanning();
      devConsole.toggle();
      return;
    }
    if (action === 'straight' || action === 'unsnap') {
      event.preventDefault();
      const held = action === 'straight' ? 'shift' : 'alt';
      holds.set(event.code || key, held);
      input.held[held] = true;
      return showPreview();
    }
    if (action === 'copy' || action === 'cut' || action === 'paste') {
      event.preventDefault();
      if (!event.repeat && !input.press) editor.clipboardKey(action === 'copy' ? 'c' : action === 'cut' ? 'x' : 'v');
      return;
    }
    if (action === 'undo' || action === 'redo' || action === 'redoAlt') {
      event.preventDefault();
      return action === 'undo' ? undo() : redo();
    }
    const cursor = action.startsWith('cursor');
    const direction = cursor ? action.slice(6).toLowerCase() : action;
    if ((cursor || action === 'confirm' || action === 'zoomIn' || action === 'zoomOut') &&
        editor.mapKey(event, action, PAN[direction])) {
      event.preventDefault();
      editor.describeCursor();
      return;
    }
    if (direction && PAN[direction]) {
      event.preventDefault();
      panning.set(event.code || key, PAN[direction]);
      return;
    }
    event.preventDefault();
    // Holding a tool key must not cycle its groups or toggle a mode repeatedly.
    if (event.repeat && !['raise', 'lower', 'smaller', 'larger'].includes(action)) return;
    if (action === 'stepBack') {
      if (!closePopup()) stepBack();
      // A popup can return focus from a clicked choice to its opener.
      else if (target === clicked) clicked = document.activeElement;
    } else if (action === 'pause') {
      playback.togglePause();
    } else if (action === 'tiles' && !tilesButton.hidden) {
      tilesButton.click();
    } else if (action === 'overlay') {
      const all = choices('overlay');
      choose('overlay', { index: (all.findIndex((choice) => choice.checked) + 1) % all.length });
    } else if (action === 'mute') {
      playback.toggleMute();
    } else {
      editor.shortcut(action);
    }
    showPreview();
  });
  window.addEventListener('keyup', (event) => {
    track(event);
    const code = event.code || event.key;
    if (event.key === ' ') {
      const tap = input.held.space === 'pending';
      input.held.space = null;
      if (tap && keys.pause === 'Space' && !document.body.hasAttribute('data-watch') &&
          !document.querySelector('dialog[open]:not(#phases.docked)')) playback.togglePause();
    }
    panning.delete(code);
    const held = holds.get(code);
    if (held) input.held[held] = false;
    holds.delete(code);
    showPreview();
  });
  // A key let go in another window never comes back up here.
  window.addEventListener('blur', stopPanning);

  return { panByKeys, stopPanning };
}
