// The buttons of the options strip: a picture each, their names hidden
// for screen readers and shown in the tooltip, and a padlock on those that
// a milestone has yet to unlock. Each group of them is a group of radio
// buttons, so the keyboard works as it does on any form.

import { actionFor, defaults, options, type Action } from '../keys';

/** What a button of the strip stands for. */
export interface Item {
  /** The value of its radio button. */
  value: string;
  name: string;
  icon: Element;
  /** What it is, in a few words. */
  stat: string;
  /** The key that picks it. */
  key?: string;
  shortcut?: Action;
  /** Whether `key` steps through the group, as the key of a tool does
   *  through its tabs, rather than picking this one. */
  steps?: boolean;
  /** Whether its name shows beside its picture. */
  named?: boolean;
}

let described = 0;

/** A button for `item` in the group of radio buttons called `group`. */
export function tile(group: string, item: Item): HTMLLabelElement {
  const label = document.createElement('label');
  label.className = 'choice tile';
  const input = Object.assign(document.createElement('input'), { type: 'radio', name: group, value: item.value });
  const name = Object.assign(document.createElement('span'), {
    className: item.named ? 'name' : 'visually-hidden',
    textContent: item.name,
  });
  // What it is and why it is locked, for screen readers. The tooltip shows
  // the same.
  const description = Object.assign(document.createElement('span'), {
    className: 'visually-hidden description',
    id: `described-${++described}`,
  });
  input.setAttribute('aria-describedby', description.id);
  const icon = Object.assign(document.createElement('span'), { className: 'icon' });
  icon.append(item.icon);
  const lock = Object.assign(document.createElement('span'), { className: 'lock', hidden: true });
  lock.setAttribute('aria-hidden', 'true');
  const count = Object.assign(document.createElement('span'), { className: 'deck-badge', hidden: true });
  count.setAttribute('aria-hidden', 'true');
  label.append(input, icon, name, description, lock, count);
  if (item.shortcut) label.dataset.shortcut = item.shortcut;
  else {
    const pick = actionFor(defaults, item.key);
    if (pick && options.includes(pick)) label.dataset.shortcut = pick;
  }
  if (item.key) input.setAttribute('aria-keyshortcuts', item.key);
  // The key that picks it in the corner, as on every button of the dock.
  // A key that steps through a group of buttons shows only in their
  // tooltips.
  if ((item.key?.length === 1 || item.shortcut) && !item.steps) label.append(cornerKey(item.key ?? ''));
  Object.assign(label.dataset, { name: item.name, stat: item.stat, key: item.key ?? '' });
  setLock(label, null);
  return label;
}

/** The key of a button, small in its corner, for those with a mouse. */
export function cornerKey(text: string): HTMLElement {
  const key = Object.assign(document.createElement('kbd'), { className: 'corner', textContent: text });
  key.setAttribute('aria-hidden', 'true');
  return key;
}

/** Locks the button `label` until the town has `at` people, or unlocks it
 *  with `null`. `most` is the most people the town has had. Returns whether
 *  this unlocked it. */
export function setLock(label: HTMLElement, lock: { at: number; most: number } | null): boolean {
  const input = label.querySelector('input')!;
  const wasLocked = input.disabled;
  const reason = lock ? `Unlocks at City Level ${lock.at} (now Level ${lock.most})` : '';
  input.disabled = lock !== null && !label.hasAttribute('data-previewable');
  label.dataset.lock = reason;
  const badge = label.querySelector<HTMLElement>('.lock')!;
  badge.hidden = !lock;
  badge.textContent = lock ? `L${lock.at}` : '';
  label.querySelector('.description')!.textContent = [label.dataset.stat, reason].filter(Boolean).join('. ');
  return wasLocked && !lock;
}

/** Shows the remaining deck count on a building tile, or hides it when the
 *  deck is disabled (sandbox mode). */
export function setDeckCount(label: HTMLElement, count: number | null) {
  const badge = label.querySelector<HTMLElement>('.deck-badge');
  if (!badge) return;
  if (count === null) {
    badge.hidden = true;
    label.classList.remove('deck-empty');
    return;
  }
  badge.hidden = false;
  badge.textContent = String(count);
  label.classList.toggle('deck-empty', count === 0);
}
