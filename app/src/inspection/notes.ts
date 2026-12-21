import type { roadClearance } from './road-clearance';
import { find } from '../dom';
import { BOTTOM_ROOM } from '../map/camera';
import type { PointerInput } from '../input/pointer';
import type { Tool } from '../tools/choices';
import type { Letters } from './letters';

export type Chip = string | { text: string; tone: 'score' | 'air' | 'noise' };

export function setupNotes(
  letters: Letters, input: PointerInput, activeTool: () => Tool, showPreview: () => void,
  roadObstacles: ReturnType<typeof roadClearance>,
) {
  const dock = find('#dock');
  const note = find('#note');
  let shownChips = '';
  find('#letter-pins').addEventListener('focus', input.resetMovement, true);

  /** Shows a chip for each of `chips` beside the pointer: what the tool in
   *  hand would do there, or, with `refused`, why it cannot. With `level`,
   *  the first chip is in the colour of that level. A pin or a heart that
   *  the keyboard is on has the note, whatever is in hand, until the
   *  pointer moves over the map: then the player must see what a press
   *  would cost or pull down. */
  function showChips(chips: Chip[], refused = false, level = 0, clearance: number | DOMRect = 0) {
    const pointer = input.point;
    const found = pointer && input.moved ? null : letters.focused();
    if (found) showNote([found.said], false, 0, found);
    else {
      const followEnd = typeof clearance !== 'number' && activeTool() === 'road';
      const at = clearance && input.press && !followEnd ? input.press : pointer;
      showNote(chips, refused, level, at, clearance);
    }
  }

  /** Shows the note with a chip for each of `chips`, beside the place `at`
   *  in the window. */
  function showNote(chips: Chip[], refused: boolean, level: number, at: { x: number; y: number } | null, clearance: number | DOMRect = 0) {
    note.hidden = chips.length === 0 || at === null;
    note.dataset.level = String(level);
    if (at === null || note.hidden) return;
    const text = JSON.stringify(chips);
    if (text !== shownChips) {
      shownChips = text;
      note.replaceChildren(
        ...chips.map(chip => {
          const item = document.createElement('li');
          item.textContent = typeof chip === 'string' ? chip : chip.text;
          if (typeof chip !== 'string') item.dataset.tone = chip.tone;
          return item;
        }),
      );
    }
    note.toggleAttribute('data-refused', refused);
    // Below and to the right of the pointer, or of the place `at`, or on the
    // other side of it where that would run off the window or under the tools.
    const { x, y } = at;
    const [width, height] = [note.offsetWidth, note.offsetHeight];
    // Leave the ramps in a large layout visible where the window allows.
    const plot = typeof clearance === 'number' ? null : clearance;
    const space = typeof clearance === 'number' ? clearance : Math.max(x - clearance.left, clearance.right - x) + 6;
    // A long road can fill the screen. Keep the price by its moving end
    // and use the vertical clearance below instead of the full road length.
    const gap = plot && activeTool() === 'road' ? 20
      : Math.max(20, Math.min(space, Math.max(x, window.innerWidth - x) - width - 5));
    const fitsRight = x + gap + width < window.innerWidth;
    // The road options and help can take several rows.
    const drawing = activeTool() === 'road' && at === input.point;
    const roadNote = drawing || space > 0;
    const bottom = roadNote ? dock.getBoundingClientRect().top - 4 : window.innerHeight - BOTTOM_ROOM;
    const fitsBelow = y + 22 + height < bottom;
    let top = fitsBelow ? y + 22 : y - 22 - height;
    // Never off the window: on a phone the chips can be nearly as wide as it.
    let left = Math.max(4, Math.min(fitsRight ? x + gap : x - gap - width, window.innerWidth - width - 4));
    // When neither side fits, leave room for the whole plot and the finger.
    if (plot && left < plot.right + 4 && left + width > plot.left - 4) {
      const above = Math.min(y - 36, plot.top - 8) - height;
      const below = Math.max(y + 36, plot.bottom + 8);
      top = above >= 70 || below + height > bottom ? above : below;
    }
    const blocked = !plot && drawing && roadObstacles();
    if (blocked && blocked(left, top, width, height)) {
      const opposite = fitsRight ? x - gap - width : x + gap;
      const otherTop = fitsBelow ? y - 22 - height : y + 22;
      const clear = [[left, otherTop], [opposite, top], [opposite, otherTop],
        [left, y - 60 - height], [left, y + 60]].find(([l, t]) =>
        l >= 4 && l + width <= window.innerWidth - 4 && t >= 70 && t + height <= bottom &&
        !blocked(l, t, width, height));
      if (clear) [left, top] = clear;
    }
    note.style.translate = `${left}px ${Math.max(4, top)}px`;
  }

  /** The key of the thank-you that was pressed: the note holds its line
   *  until the next press, or until the keys move the map. A finger has no
   *  other way to read it. */
  let heldThanks: string | null = null;

  /** Lets go of the line of the thank-you last pressed. Says whether one
   *  was held. */
  function letGoOfThanks(): boolean {
    if (heldThanks === null) return false;
    heldThanks = null;
    showPreview();
    return true;
  }

  /** With no tool at work under the pointer, the note says the line of the
   *  letter or of the thank-you that the pointer is over with Look in hand,
   *  or that the keyboard is on, or of the thank-you last pressed, and
   *  nothing more. The letter picked says its line in the inspector already. */
  function showLetterNote() {
    const pointer = input.point;
    const at = (activeTool() === 'look' || activeTool() === 'bulldoze') && !input.press ? pointer : null;
    const under = at ? letters.at(at.x, at.y) : null;
    letters.hover(under);
    const found = under ?? letters.focused() ?? letters.byKey(heldThanks);
    const picked = letters.picked?.key;
    const said = found && found.key !== picked ? [found.said] : [];
    showNote(said, false, 0, under ? pointer : found);
  }

  return {
    showChips, showLetterNote, letGoOfThanks,
    holdThanks(key: string | null) { heldThanks = key; },
  };
}
