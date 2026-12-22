import type { TownMap } from './scene';
import { find } from '../dom';

/** A label on a new road fades out over the last 1 / this of its time. */
const ROAD_NOTE_FADE = 5;
/** Labels on new roads show only when the map is zoomed in at least this
 *  far, px per m. */
const ROAD_NOTE_ZOOM = 0.5;
/** How far above its road a label on a new road sits, px: room for its
 *  tail, as in the page's style. */
const ROAD_NOTE_TAIL = 9;

export function setupRoadNotes(
  { sim, scene, view }: TownMap, note: HTMLElement, reservedArea: () => DOMRect | null,
  constructing: () => boolean,
) {
  const { map } = scene;
  const roadNotes = find('#road-notes');
  /** Where the labels of `roadNotes` go: x and y on the map and the share of
   *  their time left, for each, as `sim.new_roads` gives them. */
  let newRoads: Float32Array = new Float32Array(0);

  /** Labels the roads built not long ago with how drivers took to them, each
   *  thing said once. */
  function showRoadNotes() {
    newRoads = sim.new_roads();
    const notes = sim.new_road_notes();
    while (roadNotes.children.length > notes.length) roadNotes.lastElementChild!.remove();
    while (roadNotes.children.length < notes.length) roadNotes.append(document.createElement('p'));
    notes.forEach((said, index) => {
      const label = roadNotes.children[index] as HTMLElement;
      if (label.textContent !== said) label.textContent = said;
      // The same words over many roads say nothing more: only the newest
      // road keeps them.
      label.hidden = notes.lastIndexOf(said) !== index;
      // Fades out over the last part of its time.
      label.style.opacity = String(Math.min(1, newRoads[index * 3 + 2] * ROAD_NOTE_FADE));
    });
    placeRoadNotes();
  }

  /** Keeps the labels of new roads over their roads as the map moves. Zoomed
   *  far out they would cover the town, so they hide; where two would
   *  overlap, the newer road keeps its label, and the note by the pointer
   *  wins over both. */
  function placeRoadNotes() {
    const regional = map.scale.x < ROAD_NOTE_ZOOM;
    const generated = sim.generated_play();
    roadNotes.hidden = !scene.plotBounds.length || (generated && constructing()) ||
      (regional && (!generated || map.scale.x < 0.25));
    if (roadNotes.hidden) return;
    const labels = [...roadNotes.children] as HTMLElement[];
    if (labels.length === 0) return;
    // Every size is read before any style is written, so that the page is
    // laid out once.
    const sizes = labels.map((label) => [label.offsetWidth, label.offsetHeight]);
    const shown: DOMRect[] = note.hidden ? [] : [note.getBoundingClientRect()];
    if (generated) {
      for (const control of document.querySelectorAll(':is(#left, #goal-cards) > :not([hidden], #goal-cards), #time, #right > :not([hidden]), #dock')) {
        shown.push(control.getBoundingClientRect());
      }
    }
    let remaining = regional ? 2 : Infinity;
    const reserved = reservedArea();
    if (reserved) shown.push(reserved);
    for (let index = labels.length - 1; index >= 0; index--) {
      const label = labels[index];
      if (label.hidden) continue;
      const { x, y } = map.toGlobal({ x: newRoads[index * 3], y: newRoads[index * 3 + 1] });
      label.style.translate = `${Math.round(x)}px ${Math.round(y)}px`;
      // Where the label is, as its transform puts it above the point.
      const [width, height] = sizes[index];
      const box = new DOMRect(x - width / 2, y - height - ROAD_NOTE_TAIL, width, height);
      const { left, top, right, bottom } = view.groundBounds(box);
      const offScreen = regional && (box.left < 0 || box.top < 0 ||
        box.right > window.innerWidth || box.bottom > window.innerHeight);
      const overlaps = offScreen || !remaining || scene.plotBounds.some(plot =>
        left < plot.right && plot.left < right && top < plot.bottom && plot.top < bottom,
      ) || shown.some(
        (other) =>
          box.left < other.right && other.left < box.right && box.top < other.bottom && other.top < box.bottom,
      );
      label.style.visibility = overlaps ? 'hidden' : '';
      if (!overlaps) {
        shown.push(box);
        remaining--;
      }
    }
  }

  return { showRoadNotes, placeRoadNotes };
}
