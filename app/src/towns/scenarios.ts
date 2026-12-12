import { element, find } from '../dom';
import './scenarios.css';

const maps = [
  {
    id: 'river',
    name: 'River crossing',
    goal: 'Get six residents to work on the opposite bank.',
    tip: 'Connect the two banks. A street over water makes a bridge automatically.',
    roads: 'M20 9v46 M76 9v46',
    water: 'M51 -10C62 20 33 33 48 74',
    homes: 'M12 14v20m0 5v10',
    jobs: 'M84 14v16m0 6v13',
  },
  {
    id: 'freight',
    name: 'Freight district',
    goal: 'Deliver six farm loads to shops at least 250 m west of the farms.',
    tip: 'Link both western streets to the eastern farms. Workers need a way back.',
    roads: 'M8 16h31 M8 48h31 M76 8v48',
    homes: 'M13 55h20 M13 23h6m7 0h6',
    jobs: 'M13 9h20 M84 16v11m0 10v11',
  },
  {
    id: 'peak',
    name: 'Morning peak',
    goal: 'Get eight office workers in on time in a single day.',
    tip: 'Link both housing streets to the offices up north. Try splitting the morning rush.',
    roads: 'M17 16h62 M8 48h32 M56 48h32',
    homes: 'M13 55h22 M61 55h22',
    jobs: 'M22 9h52',
  },
].map(map => ({ ...map, href: `?scenario=${map.id}` }));

export function scenario(id: string) {
  return maps.find(map => map.id === id);
}

export function scenarioPicker(current: ReturnType<typeof scenario>) {
  const button = find('#scenario-button');
  const dialog = find<HTMLDialogElement>('#scenarios');
  const list = find('#scenario-list');
  if (current) {
    button.textContent = current.name;
    button.ariaLabel = `Scenarios · ${current.name}`;
  }
  for (const map of maps) {
    const link = element('a', { href: map.href });
    // These small street plans use only the fixed paths above.
    link.innerHTML = `<svg viewBox="0 0 96 64" aria-hidden="true">
      ${map.water ? `<path d="${map.water}" stroke="#68bce2" stroke-width="16"/>` : ''}
      <path d="${map.roads}" stroke-width="6"/><path d="${map.roads}" stroke="white" stroke-width="3"/>
      <path d="${map.homes}" stroke="var(--homes)" stroke-width="6" stroke-dasharray="3 3"/>
      <path d="${map.jobs}" stroke="var(--work)" stroke-width="6" stroke-dasharray="4 2"/>
    </svg>`;
    const label = element('span', { textContent: map.goal });
    label.prepend(element('strong', { textContent: map.name }));
    link.append(label, element('b', { textContent: map === current ? 'Restart' : 'Play' }));
    list.append(link);
  }
  button.addEventListener('click', () => dialog.showModal());
  return dialog;
}
