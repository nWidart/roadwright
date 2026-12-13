import { find } from './dom';
import { setupPlayback } from './playback';
import { setupSettings } from './settings';
import { available, currentSave, prepare } from './towns/keep';
import { townLibrary } from './towns/library';
import { setupSandbox } from './towns/sandbox';
import { scenarioPicker } from './towns/scenarios';
import { FIRST } from './towns/storage';

const params = new URLSearchParams(location.search);
const playing = ['play', 'map', 'seed', 'scenario', 'sandbox'].some(key => params.has(key));
if (playing) {
  await import('./main');
} else {
  await prepare();
  setupPlayback();
  setupSettings();
  setupSandbox('?map=hamlet');
  scenarioPicker();
  townLibrary();
  if (!available()) {
    find('#storage-warning').hidden = false;
    find('#scenarios p').textContent = 'Saving is unavailable. Use Menu to export your game.';
  }
  const save = currentSave();
  if (save) {
    find('#continue strong').textContent = save.name || 'My town';
    find('#continue small').textContent = save.raw === undefined
      ? `${save.people} ${save.people === 1 ? 'resident' : 'residents'}` : 'Check saved town';
    if (save.preview) {
      const image = find<HTMLImageElement>('#continue img');
      image.src = save.preview;
      image.hidden = false;
    }
    find('#continue').hidden = false;
  } else {
    find('#new-game').classList.add('ui-primary');
  }
  try {
    find('#resume-sandbox').hidden = !sessionStorage.getItem(FIRST);
  } catch { /* No tab storage. */ }
  find('#main-menu').hidden = false;
  document.body.removeAttribute('data-starting');
  window.addEventListener('pageshow', event => { if (event.persisted) location.reload(); });
}
