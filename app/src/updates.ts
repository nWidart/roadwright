import { find } from './dom';

export async function enableOfflinePlay(playing: boolean) {
  if (!('serviceWorker' in navigator)) return;
  const workers = navigator.serviceWorker;
  const check = find<HTMLButtonElement>('#check-update');
  const status = find('#update-status');
  const build = find('#build-id').textContent;
  let reload = false;

  function show(message: string, busy = false) {
    status.textContent = message;
    check.disabled = busy;
  }

  // Never reload a town or dismiss a menu dialog automatically.
  if (!playing) {
    find('#updates').hidden = false;
    workers.addEventListener('message', event => {
      if (event.source !== workers.controller || !event.data?.build || event.data.build === build) return;
      reload = true;
      show('Update ready');
      check.textContent = 'Load update';
      check.classList.add('ui-primary');
    });
    workers.addEventListener('controllerchange', () => workers.controller?.postMessage('build'));
  }

  function progress(worker: ServiceWorker) {
    function changed() {
      if (reload) return;
      if (worker.state === 'redundant') show('Download failed. Retry online.');
      else if (worker.state === 'activated') {
        show('');
        worker.postMessage('build');
      } else show('Downloading…', true);
    }
    worker.addEventListener('statechange', changed);
    changed();
  }

  async function start() {
    // An installed copy can open offline even when WebKit refuses to register again.
    let registration: ServiceWorkerRegistration;
    try {
      registration = await workers.register('./sw.js', { updateViaCache: 'none' });
    } catch {
      const current = await workers.getRegistration().catch(() => undefined);
      if (!current?.active || current.scope !== new URL('./', location.href).href) {
        show('Offline copy unavailable');
        check.onclick = start;
        return;
      }
      registration = current;
    }
    // A Home Screen app may resume without a navigation or another page load.
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden && navigator.onLine && !registration.installing && !reload) {
        void registration.update().catch(() => {});
      }
    });
    if (playing) return;
    registration.addEventListener('updatefound', () => {
      if (registration.installing) progress(registration.installing);
    });
    if (registration.installing) progress(registration.installing);
    check.onclick = async () => {
      if (reload) return location.reload();
      if (!navigator.onLine) return show('You’re offline');
      show('Checking…', true);
      try {
        await registration.update();
        if (!reload && !registration.installing && !registration.waiting) show('Up to date');
      } catch {
        show('Check failed. Retry online.');
      }
    };
    const ready = await workers.ready;
    find('#offline-ready').hidden = false;
    ready.active?.postMessage('build');
  }

  await start();
}
