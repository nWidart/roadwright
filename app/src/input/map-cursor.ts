import type { Action } from '../keys';
import type { View } from '../map/camera';
import type { PointerInput } from './pointer';

export function setupMapCursor(canvas: HTMLCanvasElement, { moveCamera, zoom }: View, input: PointerInput) {
  // The keyboard keeps its position even when a successful placement clears the preview.
  const cursor = document.createElement('div');
  cursor.id = 'map-cursor';
  cursor.hidden = true;
  document.body.append(cursor);
  const position = { x: innerWidth / 2, y: innerHeight / 2 - 40 };

  function showCursor() {
    position.x = Math.max(8, Math.min(innerWidth - 8, position.x));
    position.y = Math.max(8, Math.min(innerHeight - 8, position.y));
    cursor.hidden = false;
    cursor.style.translate = `${position.x}px ${position.y}px`;
    input.aim(position);
  }
  function hideCursor() {
    if (cursor.hidden) return;
    cursor.hidden = true;
    input.aim(null);
  }
  canvas.addEventListener('focus', () => { if (canvas.matches(':focus-visible')) showCursor(); });
  canvas.addEventListener('blur', hideCursor);
  canvas.addEventListener('pointerdown', hideCursor, true);
  canvas.addEventListener('pointermove', hideCursor, true);
  window.addEventListener('resize', () => { if (!cursor.hidden) showCursor(); });

  function mapKey(event: KeyboardEvent, action: Action, direction?: [number, number]) {
    if (event.target !== canvas || input.press) return false;
    if (direction && !cursor.hidden) {
      const step = input.held.shift ? 1 : 8;
      position.x += direction[0] * step;
      position.y += direction[1] * step;
    } else if (action === 'zoomIn' || action === 'zoomOut') {
      moveCamera(position, position, zoom() * (action === 'zoomOut' ? 0.8 : 1.25));
    } else if (action === 'confirm') {
      if (event.repeat) return true;
      if (cursor.hidden) showCursor();
      else input.confirm(position);
      return true;
    } else return false;
    showCursor();
    return true;
  }

  return mapKey;
}
