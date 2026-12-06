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
