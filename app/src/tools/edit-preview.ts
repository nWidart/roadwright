import { button, element, setText } from '../dom';
import { priced } from '../progress/pay';
import type { ToolContext } from './context';

type MapPick = (x: number, y: number) => void;
type Plan = [chips: string[], refused: boolean];

/** The simulation checks the same plan again on Apply. */
export function setupEditPreview(context: ToolContext, changed: () => void) {
  const { sim, scene, showPreview, showChips, report } = context;
  const dialog = element('dialog', { id: 'edit-preview', className: 'card' });
  const title = element('strong', { id: 'edit-title' });
  dialog.setAttribute('aria-labelledby', title.id);
  const note = element('p', { role: 'status' });
  const cancel = button('Cancel', '', () => dialog.close());
  const apply = element('button', { type: 'button', textContent: 'Apply' });
  const actions = element('div', { className: 'edit-actions' });
  actions.append(cancel, apply);
  document.body.append(dialog);
  let map: { pick: MapPick; redraw(): void } | undefined;

  // Keep the canvas available for panning and choosing a side. Other
  // controls stay inactive just as they do during a modal preview.
  function showOnMap(pick: MapPick, refresh: () => void) {
    // A raised lane moves relative to the ground when the camera turns.
    let projection = context.view.projection;
    map = {
      pick(x, y) {
        pick(x, y);
        refresh();
      },
      redraw() {
        if (projection === context.view.projection) return;
        projection = context.view.projection;
        refresh();
      },
    };
    const controls = document.querySelectorAll<HTMLElement>('body > :not(canvas, #edit-preview, [inert])');
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        dialog.close();
      }
    };
    dialog.show();
    for (const node of controls) node.inert = true;
    document.addEventListener('keydown', escape, true);
    dialog.addEventListener('close', () => {
      document.removeEventListener('keydown', escape, true);
      for (const node of controls) node.inert = false;
    }, { once: true });
  }

  dialog.onclose = () => {
    map = undefined;
    apply.onclick = null;
    showPreview();
  };

  function confirm(name: string, preview: () => Plan, build: () => boolean, options?: HTMLElement | MapPick) {
    const revision = sim.edit_revision();
    title.textContent = name;
    dialog.replaceChildren(title);
    if (options instanceof HTMLElement) dialog.append(options);
    dialog.append(note, actions);
    const refresh = () => {
      scene.preview.clear();
      if (scene.ghost) scene.ghost.visible = false;
      const [chips, refused]: Plan = sim.edit_revision() === revision
        ? preview() : [['The map changed. Select again.'], true];
      showChips([]);
      setText(note, chips.join(' · '));
      apply.disabled = refused;
    };
    if (options instanceof HTMLElement) options.onchange = refresh;
    apply.onclick = () => {
      const shown = note.textContent;
      refresh();
      if (apply.disabled || shown !== note.textContent) return;
      if (!build()) {
        report('Could not apply this edit. Check the road again.', 'refused');
        return;
      }
      dialog.close();
      changed();
    };
    if (typeof options === 'function') showOnMap(options, refresh);
    else dialog.showModal();
    refresh();
  }

  function current(): Plan {
    const note = sim.preview_note();
    return sim.preview_buildable() ? [priced(sim, [note], sim.preview_cost()), false] : [[note], true];
  }

  return { confirm, current, get map() { return map; }, get open() { return dialog.open; } };
}
