// What the pages of the admin panel are made of: number fields that show
// when they differ from the file, labelled fields and sections.

import { element } from '../dom';
import type { Files } from '../tuning';

/** A page of the admin panel, for one tuning file. */
export interface AdminPage {
  title: string;
  /** Draws the page into `root`, to change `drafts`. `saved` is the files
   *  as they are on disk. Calls `changed` after each change, and returns
   *  what draws again the parts that show the numbers at work. */
  draw(root: HTMLElement, drafts: Files, saved: Files, changed: () => void): () => void;
}

export interface Limits {
  min?: number;
  max?: number;
  step?: number;
}

/** A field for a number that starts at `value`, and calls `set` with each
 *  number typed. It is marked while it is not `saved`. */
export function numberInput(
  label: string,
  value: number,
  saved: number,
  limits: Limits,
  set: (value: number) => void,
): HTMLInputElement {
  const input = Object.assign(document.createElement('input'), { type: 'number', value: String(value), ariaLabel: label });
  if (limits.min !== undefined) input.min = String(limits.min);
  if (limits.max !== undefined) input.max = String(limits.max);
  input.step = String(limits.step ?? 'any');
  const mark = () => input.classList.toggle('changed', input.valueAsNumber !== saved);
  mark();
  input.title = `Saved: ${saved}`;
  input.addEventListener('input', () => {
    mark();
    if (!Number.isNaN(input.valueAsNumber)) set(input.valueAsNumber);
  });
  return input;
}

/** A number of a tuning file that a page shows as a field. */
export interface Setting<Key extends string> extends Limits {
  key: Key;
  name: string;
  about: string;
}

/** A field for each of `settings` of `now`, a part of a draft, marked
 *  where it differs from `then`, the same part of the saved file. */
export function settingFields<Key extends string>(
  settings: Setting<Key>[],
  now: Record<Key, number>,
  then: Record<Key, number>,
  changed: () => void,
): HTMLLabelElement[] {
  return settings.map((setting) => {
    const input = numberInput(setting.name, now[setting.key], then[setting.key], setting, (value) => {
      now[setting.key] = value;
      changed();
    });
    return field(setting.name, setting.about, input);
  });
}

/** `input` with its name over it and a few words on what it does. */
function field(name: string, about: string, input: HTMLElement): HTMLLabelElement {
  const label = element('label', { className: 'field' });
  label.append(element('span', { className: 'name', textContent: name }), input);
  label.append(element('small', { textContent: about }));
  return label;
}

/** A part of a page, with a heading and a few words on what it is for. */
export function section(title: string, about: string): HTMLElement {
  const part = element('section');
  part.append(element('h2', { textContent: title }), element('p', { className: 'about', textContent: about }));
  return part;
}

/** A table cell with `text`, a heading cell if `head`. */
export function cell(text: string | number, head = false): HTMLTableCellElement {
  return element(head ? 'th' : 'td', { textContent: String(text) });
}
