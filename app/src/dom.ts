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
