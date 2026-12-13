import { button, element, find } from './dom';
import { audioPreferences, setAudioPreferences, type AudioPreferences } from './audio/preferences';
import './desktop';
import { actionFor, actions, ariaKeys, keyLabel, defaults, readKeys, shortcutKey, shortcuts, type Action } from './keys';
import { cornerKey } from './tools/strip';
import './button-group';
import './settings.css';

const STORE = 'roadwright.keys';
export const keys = { ...defaults };
try {
  Object.assign(keys, readKeys(localStorage.getItem(STORE)));
} catch { /* Use the defaults without storage. */ }

const dialog = find<HTMLDialogElement>('#settings');
const status = find('#key-status');
const instructions = status.textContent;
export function binding(action: Action) {
  return keyLabel(keys[action]);
}

const bindings = new Map<Action, HTMLButtonElement>();
let listening: Action | undefined;

/** Keep tooltips, corner keys and screen reader shortcuts in step. */
function showKeys() {
  for (const control of document.querySelectorAll<HTMLElement>('[data-shortcut]')) {
    const bound = control.dataset.shortcut!.split(' ') as Action[];
    const labels = bound.map(action => keys[action]);
    const label = labels.map(keyLabel).join(' ');
    control.dataset.key = label;
    const target = control.querySelector('input') ?? control;
    target.setAttribute('aria-keyshortcuts', ariaKeys(labels));
    const corner = control.querySelector<HTMLElement>('kbd.corner');
    if (corner) {
      corner.textContent = label;
      corner.hidden = label.length > 2;
    }
  }
  find('#overlay-menu kbd').textContent = keyLabel(keys.overlay);
  const canvas = document.querySelector('canvas[role=application]');
  const cursor = [keys.cursorUp, keys.cursorLeft, keys.cursorDown, keys.cursorRight];
  canvas?.setAttribute('aria-label', 'Map of a small town. ' +
    cursor.map(keyLabel).join(', ') + ' move the cursor. ' + keyLabel(keys.confirm) +
    ' uses the tool. ' + keyLabel(keys.stepBack) + ' cancels. ' +
    keyLabel(keys.zoomIn) + ' and ' + keyLabel(keys.zoomOut) + ' zoom.');
  for (const [action, row] of bindings) {
    row.querySelector('kbd')!.textContent = listening === action ? '…' : keyLabel(keys[action]);
    row.toggleAttribute('data-changed', keys[action] !== defaults[action]);
    row.ariaPressed = String(listening === action);
  }
}

function say(message: string, error = false) {
  status.textContent = message;
  status.toggleAttribute('data-error', error);
}

function stop(message = instructions) {
  listening = undefined;
  showKeys();
  say(message);
}

function save(message: string) {
  try {
    localStorage.setItem(STORE, JSON.stringify(keys));
  } catch {
    message = 'Shortcuts only apply to this visit. Browser storage is unavailable.';
  }
  stop(message);
}

function capture(event: KeyboardEvent) {
  if (!listening || event.key === 'Tab') return;
  event.preventDefault();
  const hold = listening === 'straight' || listening === 'unsnap';
  if (event.repeat || ['Meta', 'Control'].includes(event.key) ||
      (event.key === 'Shift' && (!hold || event.ctrlKey || event.metaKey))) return;
  if (event.key === 'Escape') return stop();
  const key = event.key === 'Backspace' ? defaults[listening] : shortcutKey(event);
  if (!key) return say('Try a letter, number, punctuation or a function key. Esc cancels.', true);
  if (!hold && (key === 'Alt' || key === 'Shift')) return say('Choose a key other than a modifier.', true);
  const taken = actionFor(keys, key);
  if (taken && taken !== listening) {
    return say(`${keyLabel(key)} is already used by ${shortcuts[taken].name}. Choose another key or press Esc.`, true);
  }
  keys[listening] = key;
  save(`${shortcuts[listening].name} now uses ${keyLabel(key)}.`);
}

function setupSound() {
  const settings = audioPreferences();
  const volumes = find('#volumes');
  for (const [channel, name] of [
    ['master', 'Master'], ['music', 'Music'], ['environment', 'Environment'],
    ['effects', 'Construction and interface'],
  ] as const) {
    const label = element('label', { textContent: name });
    const slider = document.createElement('input');
    slider.type = 'range';
    slider.id = 'volume-' + channel;
    slider.valueAsNumber = settings[channel];
    const percent = element('span', { ariaHidden: 'true' });
    function showVolume() {
      percent.textContent = slider.value + '%';
      slider.ariaValueText = percent.textContent;
    }
    showVolume();
    slider.addEventListener('input', () => {
      showVolume();
      setAudioPreferences({ [channel]: slider.valueAsNumber });
    });
    label.append(slider, percent);
    volumes.append(label);
  }
  const frequency = find<HTMLSelectElement>('#music-frequency');
  frequency.value = settings.frequency;
  frequency.addEventListener('change', () => {
    setAudioPreferences({ frequency: frequency.value as AudioPreferences['frequency'] });
  });
}

export function setupSettings(opening?: () => void, changed?: () => void) {
  setupSound();
  for (const action of actions) {
    const row = button(shortcuts[action].name, '', () => {
      if (listening === action) return stop();
      row.focus();
      listening = action;
      showKeys();
      say(`Press a key for ${shortcuts[action].name}. Backspace restores its default. Esc cancels.`);
    });
    row.dataset.bind = action;
    row.append(element('kbd'));
    row.addEventListener('blur', () => { if (listening === action) stop(); });
    bindings.set(action, row);
    find('#key-' + shortcuts[action].group).append(row);
  }
  for (const button of document.querySelectorAll('#dock button[data-shortcut]')) {
    button.append(cornerKey(''));
  }
  const more = find<HTMLButtonElement>('#more-keys');
  function showExtra(on: boolean) {
    more.ariaPressed = String(on);
    more.textContent = on ? 'Tools and camera' : 'Editing and cursor';
    find('#key-groups').hidden = on;
    find('#extra-keys').hidden = !on;
  }
  more.onclick = () => showExtra(more.ariaPressed !== 'true');
  showKeys();
  const tabs = [...dialog.querySelectorAll<HTMLButtonElement>('[role=tab]')];
  function select(tab: HTMLButtonElement) {
    for (const item of tabs) {
      item.ariaSelected = String(item === tab);
      item.tabIndex = item === tab ? 0 : -1;
      find('#' + item.getAttribute('aria-controls')).hidden = item !== tab;
    }
  }
  for (const tab of tabs) tab.onclick = () => select(tab);
  const trigger = find(opening ? '#settings-button' : '#menu-settings');
  trigger.addEventListener('click', () => {
    opening?.();
    trigger.focus();
    showExtra(false);
    select(tabs[0]);
    say(instructions);
    dialog.showModal();
  });
  find('#settings-close').addEventListener('click', () => dialog.close());
  find('#reset-keys').addEventListener('click', () => {
    Object.assign(keys, defaults);
    save('Default shortcuts restored.');
  });
  dialog.addEventListener('keydown', capture);
  dialog.addEventListener('close', () => {
    stop();
    changed?.();
  });
  return dialog;
}
