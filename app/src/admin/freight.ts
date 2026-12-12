// The Freight page of the admin panel: `tuning/freight.json`. How fast
// producers make loads of goods, and how often the buildings that take
// them want one.

import { freight_load_time } from '../pkg/sim_wasm.js';
import { element } from '../dom';
import type { Files } from '../tuning';
import { type AdminPage, type Setting, cell, section, settingFields } from './fields';
import { models } from './buildings';

type Freight = Files['freight'];

/** The kind number of production buildings in the simulation. */
const PRODUCTION = 3;

const SETTINGS: Setting<keyof Freight>[] = [
  { key: 'work_per_load', name: 'Work per load', about: 'Seconds of one worker that go into a load', min: 5, step: 5 },
  { key: 'quickest_load', name: 'Quickest load', about: 'The quickest any producer makes a load, s', min: 1, step: 1 },
  { key: 'want_after', name: 'Want after', about: 'Seconds before ordering again, per product at medium and large shops. At most Delivery fresh', min: 0, step: 1 },
  { key: 'delivery_fresh', name: 'Delivery fresh', about: 'How long a delivery counts as recent for satisfaction, s', min: 5, step: 5 },
];

export const freightPage: AdminPage = {
  title: 'Freight',
  draw(root, drafts, saved, changed) {
    const loads = section(
      'Loads',
      'Producers make loads as fast as their workers allow, with one load on the way per order. Medium and large shops order each product separately. A producer with no workers sends nothing.',
    );
    const grid = element('div', { className: 'fields' });
    grid.append(...settingFields(SETTINGS, drafts.freight, saved.freight, changed));
    loads.append(grid);

    const preview = section('Each producer', 'How often each producer, with every job filled, has a load ready. Its jobs are on the Buildings page.');
    const scroll = element('div', { className: 'scroll' });
    preview.append(scroll);
    const redraw = () => {
      const table = element('table', { className: 'preview' });
      const head = element('tr');
      for (const name of ['Building', 'Workers', 'Load every', 'Loads a minute']) head.append(cell(name, true));
      table.createTHead().append(head);
      const body = table.createTBody();
      for (const model of models().filter((model) => model.kind === PRODUCTION)) {
        const workers = drafts.buildings.models[model.key as keyof Files['buildings']['models']].places;
        const seconds = freight_load_time(workers);
        const row = element('tr');
        row.append(cell(model.name, true), cell(workers), cell(`${Math.round(seconds)} s`), cell((60 / seconds).toFixed(1)));
        body.append(row);
      }
      scroll.replaceChildren(table);
    };
    redraw();
    root.append(loads, preview);
    return redraw;
  },
};
