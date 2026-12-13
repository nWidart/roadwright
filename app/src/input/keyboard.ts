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
  const statsButton = find<HTMLButtonElement>('#stats-button');
  const tilesButton = find<HTMLButtonElement>('#tiles-button');
  const panning = new Map<string, [number, number]>();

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
    const step = (PAN_SPEED * seconds) / length;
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
    if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]')) return;
    const target = event.target;
    if (target instanceof HTMLElement && (target.isContentEditable ||
      target.closest('select, textarea, input:not([type=radio]):not([type=checkbox])'))) return;
    const key = event.key;
    if (key === 'Tab' || key === 'Enter' || key.startsWith('Arrow')) clicked = null;
    if ((key === ' ' || key.startsWith('Arrow')) && target instanceof Element &&
      target !== clicked && target.closest('button, input')) return;
    const action = actionFor(keys, shortcutKey(event));
    if (action === 'turnLeft' || action === 'turnRight') {
      event.preventDefault();
      if (!input.press && !event.repeat) view.turn(action === 'turnLeft' ? -1 : 1);
      return;
    }
    if (document.body.hasAttribute('data-watch')) {
      if (key === 'Escape' || (action === 'watch' && !event.repeat)) {
        event.preventDefault();
        document.body.removeAttribute('data-watch');
        statsButton.focus();
      }
      return;
    }
    if (action === 'watch' && !event.repeat) {
      event.preventDefault();
      closePopup();
      setTool('look');
      stopInspecting();
      panning.clear();
      tooltip.hide();
      document.body.setAttribute('data-watch', '');
      return;
    }
    if (event.code === 'Backquote' && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      devConsole.toggle();
      return;
    }
    // Alt changes snapping even when the pointer stays still.
    if (event.altKey) return showPreview();
    if (event.ctrlKey || event.metaKey) {
      const key = event.key.toLowerCase();
      if (!event.shiftKey && (key === 'c' || key === 'x' || key === 'v')) {
        event.preventDefault();
        if (!event.repeat && !input.press) editor.clipboardKey(key);
      } else if (key === 'z' || key === 'y') {
        event.preventDefault();
        if (key === 'y' || event.shiftKey) redo();
        else undo();
      }
      return;
    }
    const direction = key.startsWith('Arrow') ? key.slice(5).toLowerCase() : action;
    if (!action && editor.mapKey(event, direction ? PAN[direction] : undefined)) {
      event.preventDefault();
      editor.describeCursor();
      return;
    }
    if (direction && PAN[direction]) {
      event.preventDefault();
      panning.set(event.code || key, PAN[direction]);
      return;
    }
    if (action) event.preventDefault();
    if (key === 'Escape') {
      if (!closePopup()) stepBack();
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
      editor.shortcut(action, key);
    }
    showPreview();
  });
  window.addEventListener('keyup', (event) => {
    track(event);
    panning.delete(event.code || event.key);
    showPreview();
  });
  // A key let go in another window never comes back up here.
  window.addEventListener('blur', () => panning.clear());

  return { panByKeys, stopPanning: () => panning.clear() };
}
