// The buttons of the options strip: a picture each, their names hidden
// for screen readers and shown in the tooltip, and a padlock on those that
// a milestone has yet to unlock. Each group of them is a group of radio
// buttons, so the keyboard works as it does on any form.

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
}

let described = 0;

/** A button for `item` in the group of radio buttons called `group`. */
export function tile(group: string, item: Item): HTMLLabelElement {
  const label = document.createElement('label');
  label.className = 'choice tile';
  const input = Object.assign(document.createElement('input'), { type: 'radio', name: group, value: item.value });
  const name = Object.assign(document.createElement('span'), { className: 'visually-hidden', textContent: item.name });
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
  label.append(input, icon, name, description, lock);
  if (item.key) input.setAttribute('aria-keyshortcuts', item.key);
  // A number key in the corner. A letter that steps through a group of
  // buttons shows only in their tooltips.
  if (item.key && /^\d$/.test(item.key)) {
    const key = Object.assign(document.createElement('kbd'), { className: 'corner', textContent: item.key });
    key.setAttribute('aria-hidden', 'true');
    label.append(key);
  }
  Object.assign(label.dataset, { name: item.name, stat: item.stat, key: item.key ?? '' });
  setLock(label, null);
  return label;
}

/** Locks the button `label` until the town has `at` people, or unlocks it
 *  with `null`. `most` is the most people the town has had. Returns whether
 *  this unlocked it. */
export function setLock(label: HTMLElement, lock: { at: number; most: number } | null): boolean {
  const input = label.querySelector('input')!;
  const wasLocked = input.disabled;
  const reason = lock ? `Unlocks at ${lock.at} people (now ${lock.most})` : '';
  input.disabled = lock !== null;
  label.dataset.lock = reason;
  const badge = label.querySelector<HTMLElement>('.lock')!;
  badge.hidden = !lock;
  badge.textContent = lock ? String(lock.at) : '';
  label.querySelector('.description')!.textContent = [label.dataset.stat, reason].filter(Boolean).join('. ');
  return wasLocked && !lock;
}
