// The Levels page of the admin panel: `tuning/levels.json`. What each
// level asks of the town, and what clearing it pays.

import { Sim } from '../pkg/sim_wasm.js';
import { element } from '../dom';
import type { Files } from '../tuning';
import { dollars } from '../progress/pay';
import { unlockNames } from '../progress/unlocks';
import { type AdminPage, type Setting, cell, section, settingFields } from './fields';

type Levels = Files['levels'];

/** How many levels the preview shows. */
const LEVELS_SHOWN = 20;

const SETTINGS: Setting<keyof Levels>[] = [
  { key: 'first_flow', name: 'First flow', about: 'Traffic flow, from 0 to 1, needed up to the easy levels', min: 0, max: 1, step: 0.01 },
  { key: 'easy_levels', name: 'Easy levels', about: 'Levels that need only the first flow, while the player learns', min: 0, step: 1 },
  { key: 'more_flow', name: 'More flow', about: 'How much more flow each level after them needs', min: 0, max: 1, step: 0.01 },
  { key: 'first_satisfaction', name: 'First satisfaction', about: 'Satisfaction, from 0 to 1, needed at Level 1', min: 0, max: 1, step: 0.01 },
  { key: 'more_satisfaction', name: 'More satisfaction', about: 'How much more each level after needs', min: 0, max: 1, step: 0.01 },
  { key: 'most_target', name: 'Most target', about: 'The most flow or satisfaction any level needs', min: 0, max: 1, step: 0.01 },
  { key: 'money_per_job', name: 'Money per job', about: 'Dollars per job for the first 20, then a third per job through 80', min: 0, step: 10 },
];

const percent = (share: number) => `${Math.round(share * 100)}%`;

export const levelsPage: AdminPage = {
  title: 'Levels',
  draw(root, drafts, saved, changed) {
    const [now, then] = [drafts.levels, saved.levels];
    const targets = section(
      'Targets and pay',
      'What a level asks before the town moves on to the next, and what it pays. Level 1 pays the starting money instead.',
    );
    const grid = element('div', { className: 'fields' });
    grid.append(...settingFields(SETTINGS, now, then, changed));
    targets.append(grid);

    const preview = section('Each level', 'What each level asks and pays with the numbers above. The pay also hangs on the jobs of its batch: see the Buildings page.');
    const scroll = element('div', { className: 'scroll' });
    preview.append(scroll);
    const sim = new Sim();
    const rewards = Array.from({ length: LEVELS_SHOWN }, (_, i) =>
      (i === 0 ? Sim.level_unlock_labels(1) : unlockNames(sim, i + 1)).join(', '));
    sim.free();
    const redraw = () => {
      const table = element('table', { className: 'preview' });
      const head = element('tr');
      for (const name of ['Level', 'Flow needed', 'Satisfaction needed', 'Pay', 'Map tiles']) head.append(cell(name, true));
      head.append(Object.assign(cell('Unlocks', true), { className: 'words' }));
      table.createTHead().append(head);
      const body = table.createTBody();
      for (let level = 1; level <= LEVELS_SHOWN; level++) {
        const [flow, satisfaction, money, tiles] = Sim.level_numbers(level);
        const row = element('tr');
        row.append(cell(level, true), cell(percent(flow)), cell(percent(satisfaction)));
        row.append(cell(dollars(money)), cell(tiles || ''), Object.assign(cell(rewards[level - 1]), { className: 'words' }));
        body.append(row);
      }
      scroll.replaceChildren(table);
    };
    redraw();
    root.append(targets, preview);
    return redraw;
  },
};
