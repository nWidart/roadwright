import { render, type TemplateResult } from 'lit-html';

/** Moving a keyed row can blur its button. Give it focus again if it stayed in the panel. */
export function renderPanel(root: HTMLElement, contents: TemplateResult) {
  const focused = document.activeElement;
  render(contents, root);
  if (focused instanceof HTMLButtonElement && focused !== document.activeElement && root.contains(focused)) {
    focused.focus({ preventScroll: true });
  }
}
