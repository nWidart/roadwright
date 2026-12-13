import { find } from './dom';

const params = new URLSearchParams(location.search);
const playing = ['play', 'map', 'seed', 'scenario', 'sandbox'].some(key => params.has(key));
const startup = find('#startup');
const message = find('#startup strong');
const simple = find<HTMLAnchorElement>('#simple-map');

async function enableOfflinePlay() {
  if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return;
  await navigator.serviceWorker.register('./sw.js');
  if (playing) return;
  await navigator.serviceWorker.ready;
  find('#offline-ready').hidden = false;
}

// A browser process can disappear without rejecting the import. On its
// next attempt let the player choose 2D before the same code runs again.
const opening = 'roadwright.starting';
function clearOpening() {
  try { sessionStorage.removeItem(opening); } catch { /* Tab storage is optional. */ }
}

async function start() {
  if (playing) {
    try {
      if (sessionStorage.getItem(opening)) {
        clearOpening();
        message.textContent = 'The last start was interrupted.';
        return recover();
      }
      sessionStorage.setItem(opening, '1');
    } catch { /* The game can run without tab storage. */ }
    window.addEventListener('pagehide', clearOpening);
    message.textContent = 'Opening town…';
    try {
      await import('./main');
    } finally {
      clearOpening();
      window.removeEventListener('pagehide', clearOpening);
    }
  } else {
    const { showMenu } = await import('./menu');
    await showMenu();
  }
  startup.hidden = true;
  // Download the offline copy after the first frame. Storage is optional.
  void enableOfflinePlay().catch(() => {});
}

function recover() {
  startup.setAttribute('data-retry', '');
  if (playing && !params.has('simple')) {
    // Creating a save may already have changed ?new to ?play.
    const url = new URL(location.href);
    url.searchParams.set('simple', '');
    simple.href = url.href;
    simple.hidden = false;
  }
}

const slow = setTimeout(recover, 12000);
start().catch(error => {
  message.textContent = 'Could not start Roadwright. Try again or return to the menu.';
  recover();
  console.error(error);
}).finally(() => clearTimeout(slow));
