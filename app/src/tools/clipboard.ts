import { find, setText } from '../dom';
import { DASH, dashes, eachLine, polyline } from '../map/draw';
import { drawArrows } from '../map/roads';
import { priced } from '../progress/pay';
import { INK, REFUSED } from '../theme';
import type { Point, Press } from '../input/pointer';
import type { Drawing, ToolContext } from './context';
import './clipboard.css';

type Corner = [number, number];
type Box = [number, number, number, number];
const BLUE = 0x226ada;

export function setupClipboard(
  context: ToolContext, drawing: Drawing, close: () => void, changed: () => void,
) {
  const { sim, input, view: { toMap }, scene: { preview, map }, report, showPreview, showChips } = context;
  const panel = find('#copy-panel');
  const title = find('#copy-title');
  const instructions = find('#copy-instructions');
  const selection = find('#copy-selection');
  const roads = find<HTMLInputElement>('#copy-roads');
  const buildings = find<HTMLInputElement>('#copy-buildings');
  const roadCount = find('#copy-road-count');
  const buildingCount = find('#copy-building-count');
  const copy = find<HTMLButtonElement>('#copy-take');
  const cut = find<HTMLButtonElement>('#copy-cut');
  const paste = find<HTMLButtonElement>('#copy-paste');
  const again = find('#copy-again');
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  for (const [button, key] of [[copy, 'C'], [cut, 'X'], [paste, 'V']] as const) {
    button.dataset.key = (mac ? '⌘' : 'Ctrl+') + key;
    button.setAttribute('aria-keyshortcuts', `Control+${key} Meta+${key}`);
  }
  find('button[data-tool=copy]').dataset.key = copy.dataset.key;

  let first: Corner | null = null;
  let box: Box | null = null;
  let pasting = false;
  let pending: 'c' | 'x' | null = null;
  let selected = '';
  let contents = '';

  function activate(on: boolean) {
    panel.hidden = !on;
    first = null;
    box = null;
    pending = null;
    pasting = false;
    selection.hidden = false;
    again.hidden = true;
    title.textContent = 'Copy area';
  }

  function beginPaste() {
    if (!contents) return report('Select an area to copy first.', 'refused');
    pasting = true;
    selection.hidden = true;
    again.hidden = false;
    title.textContent = 'Paste area';
    instructions.textContent = `${contents}. Click to place a copy. Esc to finish.`;
    showPreview();
  }

  function take(remove: boolean) {
    if (!box || !sim.copy_area(...box, roads.checked, buildings.checked, remove)) {
      return report('Select a whole road or building first.', 'refused');
    }
    contents = selected;
    paste.disabled = false;
    report(`${remove ? 'Cut' : 'Copied'} ${contents}`, remove ? 'undo' : 'tool');
    beginPaste();
    if (remove) changed();
  }

  function shortcut(key: 'c' | 'x' | 'v') {
    if (key === 'v') return beginPaste();
    if (!pasting && box && !copy.disabled) return take(key === 'x');
    activate(true);
    pending = key;
    title.textContent = key === 'x' ? 'Cut area' : 'Copy area';
    showPreview();
  }

  function highlight(color: number) {
    const pixel = 1 / map.scale.x;
    const lines = sim.preview_lines();
    const kinds = sim.preview_line_kinds();
    const oneWay: number[] = [];
    let road = 0;
    eachLine(lines, 0, (a, b, start) => {
      const width = Math.max(3 * pixel, kinds[road]);
      polyline(preview, lines, a, b);
      preview.stroke({ color: INK, width: width + 2 * pixel, alpha: 0.8 });
      polyline(preview, lines, a, b);
      preview.stroke({ color, width, alpha: 0.83 });
      if (kinds[road + 1]) oneWay.push(...lines.subarray(start, b));
      else {
        dashes(preview, lines, DASH[0], DASH[1], a, b);
        preview.stroke({ width: pixel, color: 0xffffff, alpha: 0.8 });
      }
      road += 2;
    });
    drawArrows(preview, oneWay, 0xffffff, 1);
    drawing.drawRoom(color);
  }

  function draw() {
    const { point, press } = input;
    if (pasting && point && !press?.pans) {
      sim.paste_preview(...toMap(point));
      const valid = sim.preview_buildable();
      highlight(valid ? BLUE : REFUSED);
      drawing.showSolidLayout(true);
      const note = [sim.preview_note()];
      const gap = preview.getLocalBounds().width * map.scale.x / 2 + 12;
      return showChips(valid ? priced(note, sim.preview_cost()) : note, !valid, 0, gap);
    }
    showChips([]);
    if (pasting) return;
    const dragging = press?.dragged && !press.pans;
    const from = first ?? (dragging ? toMap(press) : null);
    const bounds: Box | null = from && point ? [...from, ...toMap(point)] : box;
    let streets = 0, plots = 0;
    if (bounds) {
      const [x, y, x2, y2] = bounds;
      const pixel = 1 / map.scale.x;
      const left = Math.min(x, x2), top = Math.min(y, y2);
      const width = Math.abs(x2 - x), height = Math.abs(y2 - y);
      preview.rect(left, top, width, height).fill({ color: BLUE, alpha: 0.1 })
        .stroke({ color: INK, width: 4 * pixel });
      preview.rect(left, top, width, height).stroke({ color: 0xffffff, width: 2 * pixel });
      [streets, plots] = sim.area_preview(...bounds, roads.checked, buildings.checked);
      highlight(BLUE);
    }
    setText(roadCount, bounds ? String(streets) : '–');
    setText(buildingCount, bounds ? String(plots) : '–');
    const parts = [];
    if (roads.checked && streets) parts.push(streets === 1 ? '1 road segment' : `${streets} road segments`);
    if (buildings.checked && plots) parts.push(plots === 1 ? '1 building' : `${plots} buildings`);
    selected = parts.join(' · ');
    copy.disabled = cut.disabled = !box || !selected || !!dragging;
    setText(instructions, first ? 'Choose the opposite corner.'
      : pending === 'x' ? 'Drag to cut immediately. Residents in cut buildings leave town.'
      : pending === 'c' ? 'Drag to copy the checked items.'
      : !box ? 'Drag a box around whole road segments and buildings.'
      : !streets && !plots ? 'No whole items inside. Drag a larger box.'
      : !selected ? 'Check a type to include it.'
      : plots && buildings.checked ? 'Cut removes buildings and their residents. Copy leaves them here.'
      : 'Choose Copy or Cut, then click where the layout should go.');
  }

  function release(press: Press, point: Point) {
    const end = toMap(point);
    if (pasting) {
      if (!sim.paste_area(...end)) return report(sim.preview_note(), 'refused');
      report('Pasted ' + contents, 'place');
      input.clearPoint();
      return changed();
    }
    if (!press.dragged && !first) {
      first = end;
      box = null;
    } else {
      box = [...(first ?? toMap(press)), ...end];
      first = null;
    }
    showPreview();
    if (box && pending && !copy.disabled) take(pending === 'x');
  }

  panel.addEventListener('change', showPreview);
  copy.addEventListener('click', () => take(false));
  cut.addEventListener('click', () => take(true));
  paste.addEventListener('click', beginPaste);
  again.addEventListener('click', () => { activate(true); showPreview(); });
  find('#copy-close').addEventListener('click', close);
  return { activate, draw, release, shortcut };
}
