import { element, find } from '../dom';
import scenarios from './scenarios.json';
import './scenarios.css';

const maps = scenarios.map(map => ({ ...map, href: `?scenario=${map.id}` }));

export function scenario(id: string) {
  return maps.find(map => map.id === id);
}

export function scenarioPicker() {
  const dialog = find<HTMLDialogElement>('#scenarios');
  const list = find('#scenario-list');
  find<HTMLAnchorElement>('#fresh-map').href = `?seed=${crypto.getRandomValues(new Uint32Array(1))[0]}&new`;
  for (const map of maps) {
    const link = element('a', { href: map.href + '&new' });
    // These small street plans use only the fixed paths above.
    link.innerHTML = `<svg viewBox="0 0 96 64" aria-hidden="true">
      ${map.water ? `<path d="${map.water}" stroke="#68bce2" stroke-width="16"/>` : ''}
      <path d="${map.roads}" stroke-width="6"/><path d="${map.roads}" stroke="white" stroke-width="3"/>
      <path d="${map.homes}" stroke="var(--homes)" stroke-width="6" stroke-dasharray="3 3"/>
      <path d="${map.jobs}" stroke="var(--work)" stroke-width="6" stroke-dasharray="4 2"/>
    </svg>`;
    const label = element('span', { textContent: map.goal });
    label.prepend(element('strong', { textContent: map.name }));
    link.append(label, element('b', { textContent: 'Play' }));
    list.append(link);
  }
  find('#new-game').addEventListener('click', () => dialog.showModal());
}
