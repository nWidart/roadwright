import { button, element, setText } from '../dom';
import { priced } from '../progress/pay';
import type { ToolContext } from './context';

type Plan = [chips: string[], refused: boolean];

/** Hold the map position still while the player checks the price and the
 *  affected buildings. The simulation checks the same plan again on Apply. */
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
  dialog.onclose = () => {
    apply.onclick = null;
    showPreview();
  };

  function confirm(name: string, preview: () => Plan, build: () => boolean, options?: HTMLElement) {
    const revision = sim.edit_revision();
    title.textContent = name;
    dialog.replaceChildren(title);
    if (options) dialog.append(options);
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
    if (options) options.onchange = refresh;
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
    dialog.showModal();
    refresh();
  }

  function current(): Plan {
    const note = sim.preview_note();
    return sim.preview_buildable() ? [priced(sim, [note], sim.preview_cost()), false] : [[note], true];
  }

  return { confirm, current, get open() { return dialog.open; } };
}
