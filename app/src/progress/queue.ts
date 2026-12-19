import { button, element, find } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';

/** Read once on opening Overview. Keep the time of the reading visible as
 * the clock runs, and discard both actions if the map changes. */
export function queueReview(sim: Sim, focus: (x: number, y: number, node?: number) => void) {
  const card = element('section', { id: 'queue-review', hidden: true });
  find('#town-history').after(card);
  let revision = 0;

  function current() {
    if (!card.hidden && revision !== sim.edit_revision()) card.hidden = true;
    return !card.hidden;
  }

  function show() {
    const report = sim.queue_advice();
    card.hidden = !report;
    if (!report) return;
    revision = sim.edit_revision();
    const { node, x, y, evidence, idea } = report;
    report.free();
    const actions = element('div');
    if (!sim.road_drawing()) {
      actions.append(button('Junction lanes', '', () => {
        if (current() && !sim.road_drawing()) focus(x, y, node);
      }));
    }
    actions.append(button('Lane delay', '', () => {
      if (current()) focus(x, y);
    }));
    card.replaceChildren(
      element('strong', { textContent: `Queue at ${sim.clock()}` }),
      element('p', { textContent: evidence }),
      element('p', { textContent: idea }),
      actions,
    );
  }
  return { show, current };
}
