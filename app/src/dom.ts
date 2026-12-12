// Small helpers for the page's elements, shared by the panels.

/** A new element of the kind `tag`, with `props` set on it. */
export function element<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}) {
  return Object.assign(document.createElement(tag), props);
}

/** Whether the player asked their system for less motion: `matches`. */
export const lessMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

/** The element of the page that `selector` names. It must be there. */
export function find<Wanted extends HTMLElement>(selector: string): Wanted {
  return document.querySelector<Wanted>(selector)!;
}

/** A button that says `text`, named `label` for a screen reader if given,
 *  which calls `click`. */
export function button(text: string, label: string, click: () => void, className = ''): HTMLButtonElement {
  const made = element('button', { type: 'button', textContent: text, className });
  if (label) made.setAttribute('aria-label', label);
  made.addEventListener('click', click);
  return made;
}

/** Sets the text of an element if it has changed, so that a screen reader
 *  is not told it again. */
export function setText(element: HTMLElement, text: string) {
  if (element.textContent !== text) element.textContent = text;
}

/** `words` with a capital letter first. */
export const capital = (words: string) => words[0].toUpperCase() + words.slice(1);

/** Lines for the reader that are raised together and not yet read out. */
let toSay: string[] = [];

/** Reads `message` out. Lines raised together, such as the day's card and
 *  a letter that came with it, are read as one: the last does not take
 *  the place of the others. A line with no full stop, such as "Road
 *  built", gets one before the line that follows it. */
export function announce(message: string) {
  if (toSay.length === 0) {
    queueMicrotask(() => {
      const ended = (line: string) => (/[.!?]$/.test(line) ? line : `${line}.`);
      find('#announce').textContent = [...toSay.slice(0, -1).map(ended), toSay.at(-1)].join(' ');
      toSay = [];
    });
  }
  toSay.push(message);
}
