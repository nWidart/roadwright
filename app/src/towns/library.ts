import { cloudEnabled } from './cloud-account';
import { button, element, find } from '../dom';
import { scenario } from './scenarios';
import {
  activeName, addTown, database, keepNow, removeTown, returnToMenu, sandbox, slots, openNewTown, switchTown,
  type Slot, type Town,
} from './keep';
import { NAME_LIMIT, generatedPlay, readFile, townFile } from './file';
import { unpack } from './storage';
import './library.css';

const dialog = element('dialog', { id: 'library', className: 'card ui-menu' });
dialog.setAttribute('aria-labelledby', 'library-title');
dialog.innerHTML = `
  <header class="ui-row">
    <h2 id="library-title">Game menu</h2>
    <button id="town-close" class="ui-icon" aria-label="Close menu">×</button>
  </header>
  <button id="return-menu" class="ui-primary">Save and return to main menu</button>
  <nav id="town-actions" aria-label="Play">
    <button id="town-goals" hidden>City goals</button>
    <button id="town-practice">All-tools copy<small>Practice in a separate autosave</small></button>
    <button id="town-sandbox"></button>
  </nav>
  <section>
    <h3 id="town-action"></h3>
    <p id="town-preview"></p>
    <form>
      <label id="practice-option" hidden><input type="checkbox" id="practice-free" /> Free roads and buses</label>
      <label for="town-name">Town name</label>
      <div>
        <input id="town-name" maxlength="${NAME_LIMIT}" autocomplete="off" required />
        <button id="town-save" class="ui-primary">Save</button>
      </div>
    </form>
    <footer>
      <button id="town-copy">Save a copy</button>
      <button id="town-export">Export</button>
      <button id="town-cancel">Cancel</button>
      <button id="town-confirm" class="ui-primary"></button>
    </footer>
  </section>
  <p role="status" id="town-status"></p>
  <button id="leave-unsaved" class="ui-danger" hidden>Return without saving…</button>
  <div id="town-saves">
    <div id="cloud" tabindex="-1" hidden></div>
    <div class="save-columns">
      <div class="local-towns">
        <header>
          <h3>On this device</h3>
          <button id="town-import">Import file…</button>
          <input id="town-file" type="file" accept=".json,application/json" hidden />
        </header>
        <ul id="town-list"></ul>
        <p id="town-empty">No other saved towns in this browser.</p>
      </div>
      <div id="backup-history" hidden></div>
    </div>
  </div>`;
document.body.append(dialog);

const name = find<HTMLInputElement>('#town-name');
const form = find<HTMLFormElement>('#library form');
const status = find('#town-status');
const file = find<HTMLInputElement>('#town-file');
const cancel = find('#town-cancel');
const confirm = find('#town-confirm');
const copy = find('#town-copy');
const save = find('#town-save');
const exportTown = find('#town-export');
const list = find('#town-list');

function describe({ map, people, scenario: id }: Pick<Town, 'map' | 'people' | 'scenario'>) {
  // Early saves used the hamlet map for every scenario, without an id.
  const base = map === 'hamlet' ? (id === undefined ? 'Hamlet map' : 'The first hamlet') : 'Map ' + map;
  return `${scenario(id ?? '')?.name ?? base} · ${people} ${people === 1 ? 'person' : 'people'}`;
}

function size(slot: Slot) {
  const bytes = slot.raw === undefined ? slot.game.byteLength : new Blob([slot.raw]).size;
  return bytes < 1024 * 1024 ? Math.ceil(bytes / 1024) + ' KB' : (bytes / (1024 * 1024)).toFixed(1) + ' MB';
}

function summary(slot: Slot) {
  return (slot.raw === undefined ? describe(slot) : 'Unreadable save') + ' · ' + size(slot);
}

function download(value: string, title: string) {
  const url = URL.createObjectURL(new Blob([value], { type: 'application/json' }));
  element('a', { href: url, download: title.replace(/[^\p{L}\p{N} _-]/gu, '_') + '.json' }).click();
  setTimeout(() => URL.revokeObjectURL(url), 30000);
}

export function uniqueName(title: string, used: Set<string>) {
  let next = title;
  for (let n = 2; used.has(next.toLowerCase()); n++) {
    const suffix = ' ' + n;
    next = title.slice(0, NAME_LIMIT - suffix.length) + suffix;
  }
  return next;
}

export function townLibrary(
  now?: () => Town, mine = () => false, makeMine?: () => void,
  practice?: (town: Town, free: boolean) => Town,
) {
  const back = find<HTMLButtonElement>('#return-menu');
  const practiceOption = find('#practice-option');
  const practiceButton = find('#town-practice');
  const leave = find('#leave-unsaved');
  leave.onclick = () => question('Return without saving?', 'Changes since the last successful save will be lost.',
    'Leave without saving', async () => returnToMenu());
  let worker: Worker | undefined;
  let timeout: number;
  function stopCheck() {
    clearTimeout(timeout);
    worker?.terminate();
    worker = undefined;
    dialog.removeAttribute('aria-busy');
  }

  function show(view: 'home' | 'practice' | 'copy' | 'import' | 'question' | 'checking', title: string, details: string) {
    cancel.textContent = 'Cancel';
    status.textContent = '';
    find('#town-action').textContent = title;
    find('#town-preview').textContent = details;
    leave.hidden = true;
    find('#town-actions').hidden = view !== 'home' || !now;
    practiceButton.hidden = sandbox || !mine() || !practice || !database();
    practiceOption.hidden = view !== 'practice';
    back.hidden = view !== 'home' || !now;
    find('#library section').hidden = view === 'home' && (!now || sandbox);
    find('#town-saves').hidden = view !== 'home' || sandbox;
    copy.hidden = view !== 'home' || !mine();
    exportTown.hidden = view !== 'home';
    cancel.hidden = view === 'home';
    form.hidden = view === 'question' || view === 'checking';
    save.hidden = view === 'import';
    save.textContent = view === 'copy' ? 'Save copy' : 'Save';
    if (view === 'practice') save.textContent = 'Create and open';
    confirm.className = view === 'question' ? 'ui-danger' : 'ui-primary';
    confirm.hidden = view !== 'question' && view !== 'import';
    confirm.onclick = null;
    form.onsubmit = null;
    if (form.hidden) cancel.focus();
  }

  let towns: Slot[] = [];
  async function attempt(run: () => Promise<void>) {
    if (dialog.inert) return;
    const focused = document.activeElement;
    dialog.inert = true;
    try {
      await run();
    } catch (error) {
      leave.hidden = back.hidden;
      status.textContent = error instanceof Error && error.message === 'changed'
        ? 'This town changed in another tab. Reopen the library.'
        : 'Could not save. Check browser storage and free space.';
    } finally {
      dialog.inert = false;
      if (dialog.open && focused instanceof HTMLElement) focused.focus();
    }
  }

  // The town on screen may not have had its first autosave yet.
  function usedNames(renaming: boolean) {
    const names = new Set(towns.filter(slot => !renaming || !slot.current).map(slot => slot.name.toLowerCase()));
    if (mine() && !renaming) names.add((activeName || 'My town').toLowerCase());
    return names;
  }

  const suggest = (title: string) => uniqueName(title, usedNames(false));

  function question(title: string, details: string, label: string, run: () => Promise<void>) {
    show('question', title, details);
    confirm.textContent = label;
    confirm.onclick = () => attempt(run);
  }

  function open(slot: Slot) {
    if (!now) return attempt(() => switchTown(slot, null));
    if (mine()) return attempt(() => switchTown(slot, now));
    question(`Open “${slot.name}”?`, 'This will leave the unsaved map. Save it first to keep your changes.',
      'Leave and open', () => switchTown(slot, null));
  }

  function remove(slot: Slot) {
    question(`Remove “${slot.name}”?`, 'This deletes the local save. Export it first if you want to keep a copy.',
      'Remove town', async () => {
        await removeTown(slot);
        await home(`Removed “${slot.name}”.`);
      });
  }

  // Older saves only identify scenarios inside the simulation. Read them
  // one at a time, away from the game, without rewriting the saves.
  function identifyMaps(rows: Slot[]) {
    const pending = rows.filter(slot => slot.map === 'hamlet' && slot.scenario === undefined && slot.raw === undefined);
    if (!pending.length) return;
    let check: Worker;
    try {
      check = new Worker(new URL('./town-check.ts', import.meta.url), { type: 'module' });
    } catch { return; }
    worker = check;
    check.onerror = () => { if (worker === check) stopCheck(); };
    async function next() {
      if (worker !== check) return;
      const slot = pending.shift();
      if (!slot) return stopCheck();
      check.onmessage = ({ data }) => {
        if (worker !== check) return;
        if (data) {
          slot.scenario = data.scenario;
          list.children[rows.indexOf(slot)].querySelector('small')!.textContent = summary(slot);
        }
        next();
      };
      try {
        const { game } = await unpack(slot);
        if (worker === check) check.postMessage({ preview: game });
      } catch {
        next();
      }
    }
    timeout = window.setTimeout(stopCheck, 10000);
    next();
  }

  function row(slot: Slot) {
    const item = element('li');
    item.dataset.key = slot.key;
    if (slot.preview) item.append(element('img', { src: slot.preview, alt: '', loading: 'lazy' }));
    const info = element('div', { className: 'town-info' });
    info.append(element('strong', { textContent: slot.name }), element('small', { textContent: summary(slot) }));
    const actions = element('div', { className: 'town-actions' });
    item.append(info, actions);
    actions.append(button('Open', 'Open ' + slot.name, () => open(slot), 'town-open ui-primary'),
      button('Export', 'Export ' + slot.name, () => attempt(async () => {
        download(slot.raw ?? townFile(await unpack(slot), slot.name), slot.name);
      })));
    if (!slot.current) actions.append(button('Remove', 'Remove ' + slot.name, () => remove(slot), 'town-remove ui-danger'));
    return item;
  }

  function edit(suggested: string, action: (title: string) => Promise<void>, mode: 'copy' | 'rename' | 'open' = 'copy') {
    name.value = suggested;
    name.select();
    form.onsubmit = event => {
      event.preventDefault();
      const title = name.value.trim();
      attempt(async () => {
        if (!title || usedNames(mode === 'rename').has(title.toLowerCase())) {
          status.textContent = title ? 'That name is already in use. Choose another.' : 'Enter a town name.';
          name.select();
          return;
        }
        await action(title);
        if (mode === 'open') return;
        await home(action === saveCurrent
          ? `Saved “${title}”. Close this window to keep playing.`
          : `Saved a separate copy. Choose Open beside “${title}” below to play it.`);
      });
    };
  }

  async function saveCurrent(next: string) {
    if (!now) return;
    if (mine()) {
      if (!await keepNow(now, next)) throw new Error('save');
    } else {
      await addTown(now(), next, true);
      makeMine?.();
    }
  }

  function startPractice(title: string, snapshot: () => Town) {
    if (!practice || !mine()) return;
    const free = find<HTMLInputElement>('#practice-free');
    free.checked = true;
    show('practice', 'All-tools copy', '');
    const explain = () => {
      const costs = free.checked ? 'No daily earnings. Turn off Free build in the town overview to pay again.'
        : 'Keep your budget and daily earnings. Roads and buses cost money.';
      find('#town-preview').textContent = `Keep this layout with all tools, all tiles and unlimited buildings. Missions are off. ${costs}\nThe copy autosaves separately. Open “${title}” from Menu to return. A sandbox starts fresh and lasts only in this tab.`;
    };
    free.onchange = explain;
    explain();
    edit(suggest(title.slice(0, NAME_LIMIT - 9) + ' practice'), next => {
      const original = snapshot();
      return openNewTown(practice(original, free.checked), next, () => original);
    }, 'open');
  }

  let refreshCloud: (() => Promise<void>) | undefined;
  async function home(message = '') {
    stopCheck();
    show('checking', 'Loading towns…', '');
    towns = [];
    if (sandbox && now) {
      show('home', '', '');
      back.textContent = 'Return to menu · Keep in this tab';
      status.textContent = 'This sandbox stays in this tab until you exit it or close the tab.';
      back.onclick = () => attempt(async () => {
        if (!await keepNow(now)) throw new Error('save');
        returnToMenu();
      });
      return;
    }
    try {
      towns = await slots();
    } catch {
      message = now ? 'Browser storage is unavailable. You can still export your town.' : 'Browser storage is unavailable.';
    }
    if (!dialog.open) return;
    const current = mine() && towns.find(slot => slot.current);
    const rows = towns.filter(slot => slot !== current);
    list.replaceChildren(...rows.map(row));
    identifyMaps(rows);
    find('#town-empty').hidden = !!list.childElementCount;
    void refreshCloud?.();
    if (!now) {
      show('home', '', '');
      status.textContent = message;
      return;
    }
    const title = mine() ? activeName || 'My town' : suggest('New town');
    const details = describe(now()) + (mine() ? ' · Autosaves here' : ' · Save as a new town to keep this map');
    show('home', 'Current town', details + (current ? ' · ' + size(current) : ''));
    status.textContent = message;
    edit(title, saveCurrent, mine() ? 'rename' : 'copy');
    exportTown.onclick = () => download(townFile(now(), title), title);
    practiceButton.onclick = () => startPractice(title, now);
    copy.onclick = () => {
      show('copy', 'Save a copy', `Autosave will continue in “${title}”.`);
      edit(suggest(title.slice(0, NAME_LIMIT - 5) + ' copy'), next => addTown(now(), next));
    };
    back.onclick = () => attempt(async () => {
      const next = name.value.trim();
      if (!next || usedNames(mine()).has(next.toLowerCase())) {
        status.textContent = 'Choose a unique town name before returning.';
        return;
      }
      await saveCurrent(next);
      returnToMenu();
    });
  }

  file.onchange = () => {
    const source = file.files?.[0];
    file.value = '';
    if (!source) return;
    if (source.size > 64 * 1024 * 1024) return home('This file is too large. Choose a town under 64 MB.');
    checkTown(source.name, () => source.text());
  };

  function playtest(level: string, read: () => Promise<string>) {
    find('#library-title').textContent = 'Playtest';
    cancel.onclick = () => dialog.close();
    dialog.showModal();
    checkTown(`Level ${level}`, read, level);
  }

  async function checkTown(label: string, read: () => Promise<string>, level?: string, restore = false) {
    stopCheck();
    show('checking', 'Checking town…', label);
    dialog.setAttribute('aria-busy', 'true');
    let check: Worker | undefined;
    function invalid() {
      if (worker !== check) return;
      if (!level) return home('This file could not be opened. Choose an intact Roadwright town from a supported version.');
      stopCheck();
      show('checking', `Could not load Level ${level}`, `Your town is unchanged. Close this window and try playtest ${level} again.`);
      cancel.textContent = 'Close';
    }
    try {
      check = new Worker(new URL('./town-check.ts', import.meta.url), { type: 'module' });
      worker = check;
      timeout = window.setTimeout(invalid, 10000);
      check.onerror = invalid;
      const value = await read();
      if (worker !== check) return;
      const { town, name: title } = readFile(value);
      check.onmessage = async ({ data }) => {
        if (worker !== check) return;
        if (!data || data.people !== town.people || (level && data.level !== Number(level))) return invalid();
        try { towns = await slots(); } catch { towns = []; }
        if (worker !== check) return;
        stopCheck();
        if (level && now) {
          town.game = data.playtest.game;
          const next = suggest(title || `Level ${level}`);
          const current = activeName || 'My town';
          const details = mine()
            ? `We’ll save “${current}” first. Return to it anytime from Load game.`
            : 'This map is unsaved. Cancel and save it from Menu first to keep your changes.';
          question(`${next} · Level ${level}`, `${town.people} people · ${data.clock}\nStart a fresh copy with $${data.playtest.cash.toLocaleString()}. ${details}`,
            'Start playtest', () => openNewTown(town, next, mine() ? now : null));
          if (mine()) confirm.focus();
          return;
        }
        town.scenario = data.scenario;
        show('import', restore ? 'Restore a local copy' : 'Import a new town', `${describe(town)} · Level ${data.level} · ${data.clock}`);
        edit(suggest(title || 'Imported town'), next => addTown(town, next, false, restore ? 'restore' : 'new'));
        confirm.textContent = restore ? 'Restore copy' : 'Import';
        confirm.onclick = () => form.requestSubmit();
      };
      check.postMessage({ game: town.game, playtest: !!level, generated: generatedPlay(town.map, sandbox) });
    } catch {
      invalid();
    }
  }
  if (now) {
    const temporary = find('#town-sandbox');
    temporary.textContent = sandbox ? 'Exit sandbox' : 'Temporary sandbox';
    temporary.onclick = () => {
      dialog.close();
      find('#sandbox-button').click();
    };
  }
  find('#town-import').onclick = () => file.click();
  async function openLibrary(cloud = false) {
    find('#library-title').textContent = now ? 'Game menu' : 'Load game';
    cancel.onclick = () => home();
    dialog.showModal();
    await home();
    if (cloud && dialog.open) find('#cloud').focus();
  }
  find(now ? '#towns' : '#load-game').onclick = () => openLibrary();
  if (!now) find('#menu-cloud').onclick = () => openLibrary(true);
  find('#town-close').onclick = () => dialog.close();
  dialog.onclose = () => {
    if (dialog.open) return;
    stopCheck();
    towns = [];
    list.replaceChildren();
    form.onsubmit = confirm.onclick = null;
  };
  dialog.onkeydown = event => event.stopPropagation();
  const db = database();
  if (db && !sandbox && cloudEnabled) {
    void import('./cloud').then(({ setupCloud }) => setupCloud(db, !!now, (name, read) => checkTown(name, read, undefined, true)))
      .then(refresh => { refreshCloud = refresh; })
      .catch(() => { status.textContent = 'Cloud saves unavailable. Local saves still work.'; });
  }
  return { dialog, playtest: sandbox ? undefined : playtest };
}
