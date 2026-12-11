// The admin panel: a page for each tuning file, to try numbers on and
// save them to the file. Only `npm run dev` serves it, as only the dev
// server can write the files. A saved file shows in the game at its next
// page load.

import init from '../pkg/sim_wasm.js';
import { element, find } from '../dom';
import { type Files, type Page, PAGES, tune, tuningFiles } from '../tuning';
import type { AdminPage } from './fields';
import { buildingsPage } from './buildings';
import { levelsPage } from './levels';
import { freightPage } from './freight';

await init();

const pages: Record<Page, AdminPage> = { buildings: buildingsPage, levels: levelsPage, freight: freightPage };
/** The files as they are on disk, and as they are being changed. */
let saved: Files = structuredClone(tuningFiles);
const drafts: Files = structuredClone(tuningFiles);
/** What each page says is wrong with its draft, if anything. */
const wrong = {} as Record<Page, string>;
/** Tunes the simulation by the draft of `page`, for the pages to show it
 *  at work. */
const retune = (page: Page) => (wrong[page] = tune(page, drafts[page]));
PAGES.forEach(retune);

const nav = find<HTMLElement>('#pages');
const root = find<HTMLElement>('#page');
const status = find<HTMLElement>('#status');
const saveButton = find<HTMLButtonElement>('#save');
const resetButton = find<HTMLButtonElement>('#reset');

const links = PAGES.map((page) => {
  const link = element('a', { href: `#${page}`, textContent: pages[page].title });
  nav.append(link);
  return [page, link] as const;
});

const isChanged = (page: Page) => JSON.stringify(drafts[page]) !== JSON.stringify(saved[page]);
const current = (): Page => {
  const page = location.hash.slice(1);
  return PAGES.includes(page as Page) ? (page as Page) : PAGES[0];
};

/** Shows what is wrong, what is not saved, and which pages changed. */
function showState() {
  const changed = PAGES.filter(isChanged);
  const errors = PAGES.filter((page) => wrong[page]);
  for (const [page, link] of links) {
    link.toggleAttribute('aria-current', page === current());
    link.classList.toggle('changed', changed.includes(page));
  }
  saveButton.disabled = changed.length === 0 || errors.length > 0;
  resetButton.disabled = !isChanged(current());
  status.classList.toggle('wrong', errors.length > 0);
  status.textContent = errors.length
    ? errors.map((page) => `${pages[page].title}: ${wrong[page]}`).join(' · ')
    : changed.length
      ? `Not saved: ${changed.map((page) => pages[page].title).join(', ')}`
      : 'Saved';
}

let redraw = () => {};

/** Draws the page the address names. */
function show() {
  const page = current();
  root.replaceChildren(element('h1', { textContent: pages[page].title }));
  redraw = pages[page].draw(root, drafts, saved, () => {
    if (!retune(page)) redraw();
    showState();
  });
  document.title = `${pages[page].title} · Roadwright admin`;
  showState();
}

saveButton.addEventListener('click', async () => {
  const changed = Object.fromEntries(PAGES.filter(isChanged).map((page) => [page, drafts[page]]));
  status.textContent = 'Saving…';
  const answer = await fetch('/admin/save', { method: 'POST', body: JSON.stringify(changed) }).catch((error) => error);
  if (answer instanceof Response && answer.ok) {
    // The dev server loads the page again for the new files, too.
    saved = structuredClone(drafts);
    show();
  } else {
    status.classList.add('wrong');
    status.textContent = `Not saved: ${answer instanceof Response ? (await answer.text()) || answer.statusText : answer}`;
  }
});

resetButton.addEventListener('click', () => {
  const page = current();
  Object.assign(drafts, { [page]: structuredClone(saved[page]) });
  retune(page);
  show();
});

window.addEventListener('hashchange', show);
window.addEventListener('beforeunload', (event) => {
  if (PAGES.some(isChanged)) event.preventDefault();
});

show();
