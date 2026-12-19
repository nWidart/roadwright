import { find } from '../dom';
import { currentSave, clearSandbox, forgetTown, keepNow, sandbox, townKept, type Town } from './keep';

export const sandboxDialog = find<HTMLDialogElement>('#sandbox-dialog');

export function setupSandbox(map: string, mine?: () => boolean, town?: () => Town, scenario?: string) {
  const button = find('#sandbox-button');
  const message = find('#sandbox-save');
  const error = find('#sandbox-error');
  const yes = find<HTMLButtonElement>('#sandbox-dialog button[value="yes"]');
  if (!town) {
    find('#new-sandbox').onclick = () => button.click();
    find('#sandbox-rules').textContent = 'Start on the first hamlet map with all tools unlocked and free roads and buses.';
  } else if (sandbox) {
    find('#sandbox-label').hidden = false;
    button.textContent = 'Exit sandbox';
    find('#sandbox-title').textContent = 'Leave the sandbox?';
    find('#sandbox-rules').textContent = 'Everything you built in this sandbox will be lost.';
    yes.textContent = 'Exit sandbox';
    find('#tiles-button').dataset.stat = 'All map tiles are open';
    find('#map-line').hidden = true;
  } else if (scenario) {
    find('#sandbox-rules').textContent =
      `Start from the original ${scenario} layout with all tools and tiles unlocked. Roads and buses are free. Buildings are unlimited. There are no missions or daily earnings.`;
  }
  button.addEventListener('click', () => {
    error.hidden = true;
    // The existing replacement offer means the player has built on a
    // map that would be lost if we left this page.
    const unsaved = !sandbox && !find('#keep-this').hidden;
    yes.hidden = unsaved;
    if (sandbox) {
      message.textContent = townKept('regular') ? `Return to “${currentSave()?.name || 'My town'}”.` : 'Start a regular town on this map.';
    } else if (unsaved) {
      message.textContent = 'This map has unsaved changes. Save this map from Menu before starting a sandbox.';
    } else {
      message.textContent = 'Your town stays safe. Starting a sandbox replaces any previous sandbox in this tab. Exiting or closing this tab discards it.';
    }
    sandboxDialog.showModal();
  });
  sandboxDialog.addEventListener('submit', async (event) => {
    if (event.submitter !== yes || yes.hidden) return;
    event.preventDefault();
    if (sandbox) {
      await forgetTown();
      location.replace(townKept('regular') ? '?play' : map);
      return;
    }
    if (town && mine?.() && !await keepNow(town)) {
      error.textContent = 'Your town could not be saved. Stay here to keep your changes.';
      error.hidden = false;
      return;
    }
    try {
      clearSandbox();
    } catch {
      error.textContent = 'This tab cannot store a sandbox. Allow browser storage to start one.';
      error.hidden = false;
      return;
    }
    location.replace(map + '&sandbox');
  });
}
