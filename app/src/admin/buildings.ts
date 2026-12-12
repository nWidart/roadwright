// The Buildings page of the admin panel: `tuning/buildings.json`. Each
// building's numbers, how its weight changes over the levels, how a
// level's batch is put together, and what each level hands out with them.

import { Sim, model_count, model_key, model_kind, model_name } from '../pkg/sim_wasm.js';
import { element } from '../dom';
import { dollars } from '../progress/pay';
import type { Files } from '../tuning';
import { type AdminPage, type Limits, type Setting, cell, numberInput, section, settingFields } from './fields';

type Buildings = Files['buildings'];
type Building = Buildings['models']['small_residential'];

/** How many levels the preview shows. */
const LEVELS_SHOWN = 15;

const KINDS = ['Homes', 'Shops', 'Offices', 'Production'];
const SIZES = ['small', 'medium', 'large', 'production', 'supplier'];

interface Model {
  key: string;
  name: string;
  kind: number;
}

let read: Model[] | undefined;
/** Each model, by its number in the simulation, read once the simulation
 *  is loaded. */
export const models = () =>
  (read ??= Array.from({ length: model_count() }, (_, model) => ({
    key: model_key(model),
    name: model_name(model),
    kind: model_kind(model),
  })));

/** A number of a building that the table shows: one of its fields, or a
 *  part of one that holds a strength and a reach. */
interface Column extends Limits {
  key: 'level' | 'weight' | 'width' | 'depth' | 'places' | 'shoppers' | 'air' | 'noise';
  part?: 0 | 1;
  name: string;
  about: string;
}

const COLUMNS: Column[] = [
  { key: 'level', name: 'Level', about: 'The level it first comes at', min: 1, step: 1 },
  { key: 'weight', name: 'Weight', about: 'How much more or less often it comes than others of its size. 0: never', min: 0, step: 0.1 },
  { key: 'width', name: 'Width', about: 'How much of the road it takes up, m', min: 1, step: 1 },
  { key: 'depth', name: 'Depth', about: 'How far back from the road it goes, m', min: 1, step: 1 },
  { key: 'places', name: 'Places', about: 'Residents in a home, jobs in any other building', min: 1, step: 1 },
  { key: 'shoppers', name: 'Shoppers', about: 'Shoppers a shop can take at once', min: 0, step: 1 },
  { key: 'air', part: 0, name: 'Air', about: 'Air pollution, from 0 to 1', min: 0, max: 1, step: 0.01 },
  { key: 'air', part: 1, name: 'Air reach', about: 'How far the air pollution reaches, m', min: 0, step: 5 },
  { key: 'noise', part: 0, name: 'Noise', about: 'Noise, from 0 to 1', min: 0, max: 1, step: 0.01 },
  { key: 'noise', part: 1, name: 'Noise reach', about: 'How far the noise reaches, m', min: 0, step: 5 },
];

function get(building: Building, { key, part }: Column): number {
  const value = building[key];
  return typeof value === 'number' ? value : value[part ?? 0];
}

function set(building: Building, { key, part }: Column, number: number) {
  const value = building[key];
  if (typeof value === 'number') building[key as 'level'] = number;
  else value[part ?? 0] = number;
}

const BATCH: Setting<Exclude<keyof Buildings['batch'], 'job_shares'>>[] = [
  { key: 'first_jobs', name: 'First jobs', about: 'Places of work in shops and offices that Level 1 hands out', min: 0, step: 1 },
  { key: 'more_jobs', name: 'More jobs', about: 'More each level than the one before', min: 0, step: 1 },
  { key: 'most_jobs', name: 'Most jobs', about: 'The most any level hands out', min: 0, step: 1 },
  {
    key: 'production_buildings',
    name: 'Production buildings',
    about: 'A level brings the production buildings new at it, then more until it has this many',
    min: 0,
    step: 1,
  },
  { key: 'people_per_job', name: 'People per job', about: 'Homes for at least this many people per job', min: 0.1, step: 0.05 },
  { key: 'most_people_per_job', name: 'Most people per job', about: 'And at most this many', min: 0.1, step: 0.05 },
  {
    key: 'more_production_every',
    name: 'More production every',
    about: 'One of each production building at first, and one more each this many levels after it comes',
    min: 1,
    step: 1,
  },
];

const SHARES: Setting<keyof Buildings['batch']['job_shares']>[] = [
  { key: 'commercial', name: 'Shop share', about: 'Share of the jobs budget in shops', min: 0, max: 1, step: 0.05 },
  { key: 'office', name: 'Office share', about: 'Share of the jobs budget in offices', min: 0, max: 1, step: 0.05 },
];

/** The building of `key` in `file`. */
function building(file: Buildings, key: string): Building {
  return (file.models as Record<string, Building>)[key];
}

function drawModels(draft: Buildings, saved: Buildings, changed: () => void): HTMLElement {
  const part = section(
    'Each building',
    'What each building is like, the level it first comes at, and how often it comes. A changed number is marked; hover a field for its saved value.',
  );
  const table = element('table', { className: 'models' });
  const head = element('tr');
  head.append(cell('Building', true), cell('Size', true));
  for (const column of COLUMNS) {
    const th = cell(column.name, true);
    th.title = column.about;
    head.append(th);
  }
  table.createTHead().append(head);
  KINDS.forEach((kind, number) => {
    const body = element('tbody', { className: `kind-${number}` });
    const title = element('tr', { className: 'kind' });
    title.append(element('th', { textContent: kind }), element('td', { colSpan: COLUMNS.length + 1 }));
    body.append(title);
    for (const model of models().filter((model) => model.kind === number)) {
      const [now, then] = [building(draft, model.key), building(saved, model.key)];
      const row = element('tr');
      const size = Object.assign(document.createElement('select'), { ariaLabel: `${model.name} size` });
      size.append(...SIZES.map((name) => new Option(name, name)));
      size.value = now.size;
      const mark = () => size.classList.toggle('changed', size.value !== then.size);
      mark();
      size.addEventListener('change', () => {
        now.size = size.value;
        mark();
        changed();
      });
      const sizeCell = element('td');
      sizeCell.append(size);
      row.append(cell(model.name, true), sizeCell);
      for (const column of COLUMNS) {
        const label = `${model.name} ${column.name.toLowerCase()}`;
        const input = numberInput(label, get(now, column), get(then, column), column, (value) => {
          set(now, column, value);
          changed();
        });
        const td = element('td');
        td.append(input);
        row.append(td);
      }
      body.append(row);
    }
    table.append(body);
  });
  const scroll = element('div', { className: 'scroll' });
  scroll.append(table);
  part.append(scroll);
  return part;
}

function drawSizes(draft: Buildings, saved: Buildings, changed: () => void): HTMLElement {
  const part = section(
    'Sizes',
    'How the weight of each size changes over the levels after a building first comes: it starts at Start, changes by Step each level, and stops changing at Stop. Suppliers have no weight: a mine comes only with the factory that takes its ore.',
  );
  const table = element('table');
  const head = element('tr');
  head.append(cell('Size', true), cell('Start', true), cell('Step', true), cell('Stop', true));
  table.createTHead().append(head);
  const body = table.createTBody();
  for (const size of Object.keys(draft.sizes) as (keyof Buildings['sizes'])[]) {
    const row = element('tr');
    row.append(cell(size, true));
    for (const part of ['start', 'step', 'stop'] as const) {
      const input = numberInput(`${size} ${part}`, draft.sizes[size][part], saved.sizes[size][part], { step: 0.05 }, (value) => {
        draft.sizes[size][part] = value;
        changed();
      });
      const td = element('td');
      td.append(input);
      row.append(td);
    }
    body.append(row);
  }
  part.append(table);
  return part;
}

function drawBatch(draft: Buildings, saved: Buildings, changed: () => void): HTMLElement {
  const part = section(
    'Batches',
    'How a level’s batch of buildings is put together: its production buildings, then shops and offices up to their shares of the jobs budget, then homes for a few more people than all those jobs.',
  );
  const [now, then] = [draft.batch, saved.batch];
  const grid = element('div', { className: 'fields' });
  grid.append(...settingFields(BATCH, now, then, changed), ...settingFields(SHARES, now.job_shares, then.job_shares, changed));
  part.append(grid);
  return part;
}

/** The table of what each level hands out, drawn again at each change. */
function drawPreview(draft: Buildings): { part: HTMLElement; redraw: () => void } {
  const part = section(
    'What each level hands out',
    'The batch of each level with the numbers above, as a new game would hand it out. A bold number is the level the building first comes at.',
  );
  const scroll = element('div', { className: 'scroll' });
  part.append(scroll);
  const redraw = () => {
    const table = element('table', { className: 'preview' });
    const kinds = element('tr');
    kinds.append(element('th'));
    KINDS.forEach((kind, number) => {
      const span = models().filter((model) => model.kind === number).length;
      kinds.append(element('th', { colSpan: span, textContent: kind, className: `kind-${number}` }));
    });
    kinds.append(element('th', { colSpan: 3 }));
    const names = element('tr');
    names.append(cell('Level', true));
    for (const model of models()) {
      const th = cell(model.name.replace(/ (residential|commercial|office)$/, ''), true);
      th.className = `kind-${model.kind}`;
      names.append(th);
    }
    names.append(cell('Jobs', true), cell('People', true), cell('Money', true));
    table.createTHead().append(kinds, names);
    const body = table.createTBody();
    for (let level = 1; level <= LEVELS_SHOWN; level++) {
      const counts = new Array<number>(model_count()).fill(0);
      const batch = Sim.level_building_batch(level);
      for (let at = 0; at < batch.length; at += 2) counts[batch[at]] = batch[at + 1];
      let [jobs, people] = [0, 0];
      const row = element('tr');
      row.append(cell(level, true));
      models().forEach((model, number) => {
        const tuned = building(draft, model.key);
        const places = counts[number] * tuned.places;
        if (model.kind === 0) people += places;
        else jobs += places;
        const td = cell(counts[number] || '');
        if (tuned.level === level && counts[number]) td.className = 'first';
        row.append(td);
      });
      const money = Sim.level_numbers(level)[2];
      row.append(cell(jobs), cell(people), cell(dollars(money)));
      body.append(row);
    }
    scroll.replaceChildren(table);
  };
  redraw();
  return { part, redraw };
}

export const buildingsPage: AdminPage = {
  title: 'Buildings',
  draw(root, drafts, saved, changed) {
    const preview = drawPreview(drafts.buildings);
    root.append(
      drawModels(drafts.buildings, saved.buildings, changed),
      drawSizes(drafts.buildings, saved.buildings, changed),
      drawBatch(drafts.buildings, saved.buildings, changed),
      preview.part,
    );
    return preview.redraw;
  },
};
