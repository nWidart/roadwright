import { find } from './dom';

export const desktop = matchMedia('(min-width: 821px)');
export const mapTips = find<HTMLInputElement>('#map-tips');
const pinned = find<HTMLInputElement>('#pin-help');
const scale = find<HTMLSelectElement>('#ui-scale');
const guide = find('#guide');
const action = find<HTMLButtonElement>('#guide-action');
let dismissed = false;

function applyScale() {
  document.documentElement.style.setProperty('--ui-scale', scale.value);
}

try {
  const size = localStorage.getItem('roadwright.scale');
  if (size && Array.from(scale.options).some(option => option.value === size)) scale.value = size;
  mapTips.checked = localStorage.getItem('roadwright.mapTips') !== '0';
  pinned.checked = localStorage.getItem('roadwright.help') === '1';
  dismissed = localStorage.getItem('roadwright.guide') === 'off';
} catch { /* Use the defaults for this visit. */ }
applyScale();

function save() {
  try {
    localStorage.setItem('roadwright.scale', scale.value);
    localStorage.setItem('roadwright.mapTips', mapTips.checked ? '1' : '0');
    localStorage.setItem('roadwright.help', pinned.checked ? '1' : '0');
    localStorage.setItem('roadwright.guide', dismissed ? 'off' : 'on');
  } catch { /* The choices still work without storage. */ }
}

scale.addEventListener('change', () => { applyScale(); save(); });
mapTips.addEventListener('change', save);
pinned.addEventListener('change', save);
export const helpPinned = () => pinned.checked;

find('#guide-close').addEventListener('click', event => {
  dismissed = true;
  guide.hidden = true;
  if (event.detail === 0) find('#mission-toggle').focus();
  save();
});

export function restoreGuide() {
  dismissed = false;
  save();
}

export function tip(message = '', run?: () => void) {
  guide.hidden = !desktop.matches || dismissed || !message;
  if (action.textContent !== message) action.textContent = message;
  action.onclick = run ?? null;
}
