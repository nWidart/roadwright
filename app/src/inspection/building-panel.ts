// The building panel: what the player sees of a building they click. How
// satisfied it is, as the mission card counts it, what it needs and what
// would fix that, and the people who live or work there. A person in the
// list opens in the inspector, which can go back to the building.

import { button, capital, element, setText as set } from '../dom';
import { svgElement } from '../icons';
import { searchIcon } from '../progress/mission';
import { growth_slows_at, growth_stops_at } from '../pkg/sim_wasm.js';

/** A building as `Sim.inspect_building` gives it: see `sim::town::Report`. */
export interface Report {
  id: string;
  model: number;
  name: string;
  at: [number, number];
  kind: 'home' | 'shop' | 'office' | 'industry';
  places: number;
  taken: number;
  shoppers: number;
  shopping: number;
  takes: string[];
  makes: string | null;
  satisfaction: number;
  has_trip: boolean;
  needs: NeedLine[];
  people: PersonLine[];
}

interface NeedLine {
  title: string;
  state: 'pending' | 'met' | 'half' | 'unmet';
  cost: number;
  why: string;
  fix: string | null;
  focus: [number, number] | null;
}

interface PersonLine {
  id: string;
  name: string;
  doing: string;
  stuck: boolean;
  drive: number | null;
  feeling: Feeling;
  letter: boolean;
  works: boolean;
  driving: boolean;
  here: boolean;
  now: [number, number];
  other: [number, number] | null;
}

type Feeling = 'happy' | 'all-right' | 'bored' | 'leaving';

/** How bad each feeling is, for putting those worst off first. */
const WORSE: Record<Feeling, number> = { happy: 0, 'all-right': 1, bored: 2, leaving: 3 };
const FEELING_NAMES: Record<Feeling, string> = {
  happy: 'Happy',
  'all-right': 'All right, would like to go out',
  bored: 'Bored',
  leaving: 'Bored for so long they may move out',
};
const KIND_NAMES = { home: 'Home', shop: 'Shop', office: 'Office', industry: 'Industry' };


/** The face of a feeling: a round face in a colour, outlined in ink and
 *  sitting on an ink shadow, like the cards. */
function face(feeling: Feeling): SVGSVGElement {
  const svg = svgElement('svg', { viewBox: '0 0 22 23', class: `bp-face ${feeling}`, 'aria-hidden': 'true' }) as SVGSVGElement;
  const ink = { stroke: 'currentColor', 'stroke-width': 1.5, 'stroke-linecap': 'round', fill: 'none' };
  const eye = (cx: number, cy: number) => svgElement('circle', { cx, cy, r: 1.1, fill: 'currentColor' });
  const line = (d: string) => svgElement('path', { d, ...ink });
  svg.append(
    svgElement('circle', { cx: 11, cy: 12, r: 9.5, fill: 'currentColor' }),
    svgElement('circle', { cx: 11, cy: 11, r: 9.5, class: 'skin', stroke: 'currentColor', 'stroke-width': 1.6 }),
  );
  if (feeling === 'happy') {
    svg.append(
      line('M6.6 8.9q1.1-1.3 2.2 0M13.2 8.9q1.1-1.3 2.2 0'),
      svgElement('path', { d: 'M6.6 12.2q4.4 5.2 8.8 0z', fill: 'currentColor', stroke: 'currentColor', 'stroke-width': 1.3, 'stroke-linejoin': 'round' }),
      svgElement('circle', { cx: 5.4, cy: 12.4, r: 1.2, class: 'cheek' }),
      svgElement('circle', { cx: 16.6, cy: 12.4, r: 1.2, class: 'cheek' }),
    );
  } else if (feeling === 'all-right') {
    svg.append(eye(7.8, 9), eye(14.2, 9), line('M7.4 13.4q3.6 2.4 7.2 0'));
  } else if (feeling === 'bored') {
    svg.append(line('M6.4 9.2h2.8M12.8 9.2h2.8M7.8 14.2h6.4'));
  } else {
    // Worried: brows up in the middle, and a frown.
    svg.append(line('M6.2 8.2l2.6-1.1M15.8 8.2l-2.6-1.1'), eye(7.9, 10.2), eye(14.1, 10.2), line('M7.4 15.2q3.6-2.8 7.2 0'));
  }
  return svg;
}

/** How many times as long as on empty roads, written short. */
const times = (ratio: number) => `${ratio.toFixed(1)}×`;

/** How a drive of `ratio` times as long as on empty roads looks: quick
 *  while it does not slow the town's growth, bad once it stops it. */
function driveClass(ratio: number | null): string {
  if (ratio === null) return 'none';
  return ratio < growth_slows_at() ? 'quick' : ratio < growth_stops_at() ? 'slow' : 'bad';
}

export interface PanelCallbacks {
  /** Moves the map to a point. */
  goTo: (x: number, y: number) => void;
  /** Opens a person of the list in the inspector. */
  pick: (id: string) => void;
  move: (report: Report) => void;
  close: () => void;
}

export class BuildingPanel {
  /** The person whose row the pointer or the keyboard is on, to light up on
   *  the map. */
  hovered: string | null = null;
  /** The building shown, as it was last refreshed. Null when the panel is
   *  put away. */
  report: Report | null = null;
  /** The building the panel was last opened on. Opened on it again, as
   *  when going back to it from one of its people, the panel shows the
   *  same tab and rows. */
  private shownId = '';
  private tab: 'needs' | 'people' = 'needs';
  /** The order of the people's rows: those worst off first, as they were
   *  when the panel opened, so that rows do not move under the pointer. */
  private order: string[] = [];
  private rows = new Map<string, HTMLLIElement>();
  private shownNeeds = '';

  private pic = element('img', { className: 'bp-pic', alt: '' });
  private name = element('h2', { id: 'building-name' });
  private kind = element('span', { className: 'bp-kind' });
  private summary = element('span', { className: 'bp-summary' });
  private score = element('div', { className: 'bp-score' });
  private ring = element('div', { className: 'bp-ring' });
  private percent = element('b');
  private verdict = element('div', { className: 'bp-verdict' });
  private reason = element('div', { className: 'bp-reason' });
  private needsTab: HTMLButtonElement;
  private peopleTab: HTMLButtonElement;
  private needsPart = element('div', { className: 'bp-part', id: 'bp-needs', role: 'tabpanel' });
  private flow = element('div', { className: 'bp-flow' });
  private needs = element('ul', { className: 'bp-needs' });
  private peoplePart = element('div', { className: 'bp-part', id: 'bp-people', role: 'tabpanel' });
  private stats = element('div', { className: 'bp-stats' });
  private people = element('ul', { className: 'bp-people' });
  private empty = element('p', { className: 'bp-empty' });

  constructor(
    private root: HTMLElement,
    private icon: (model: number) => string,
    private callbacks: PanelCallbacks,
  ) {
    const close = button('×', 'Close', callbacks.close, 'bp-close');
    const title = element('div', { className: 'bp-title' });
    const line = element('div', { className: 'bp-line' });
    line.append(this.kind, this.summary);
    title.append(this.name, line);
    const head = element('div', { className: 'bp-head' });
    const move = button('Move', 'Move this building', () => {
      if (this.report) callbacks.move(this.report);
    }, 'bp-move');
    head.append(this.pic, title, move, close);

    this.ring.append(this.percent);
    const words = element('div');
    words.append(this.verdict, this.reason);
    this.score.append(this.ring, words);

    const tabs = element('div', { className: 'bp-tabs', role: 'tablist' });
    this.needsTab = button('Needs', '', () => this.showTab('needs'), 'bp-tab');
    this.peopleTab = button('', '', () => this.showTab('people'), 'bp-tab');
    for (const [tab, part] of [
      [this.needsTab, this.needsPart],
      [this.peopleTab, this.peoplePart],
    ] as const) {
      tab.setAttribute('role', 'tab');
      tab.setAttribute('aria-controls', part.id);
    }
    tabs.append(this.needsTab, this.peopleTab);

    this.needsPart.append(this.flow, this.needs);
    this.peoplePart.append(this.stats, this.people, this.empty);
    this.people.addEventListener('pointerleave', () => this.hover(null));
    root.setAttribute('aria-labelledby', 'building-name');
    root.replaceChildren(head, this.score, tabs, this.needsPart, this.peoplePart);
  }

  /** Shows a building with what it is like now. A building other than
   *  the one last shown starts on its needs. */
  show(report: Report) {
    if (report.id !== this.shownId) {
      this.shownId = report.id;
      this.order = [];
      this.rows.clear();
      this.people.replaceChildren();
      this.shownNeeds = '';
      this.tab = 'needs';
    }
    this.report = report;
    this.root.hidden = false;
    const icon = this.icon(report.model) ?? '';
    if (this.pic.src !== icon) this.pic.src = icon;
    set(this.name, report.name);
    set(this.kind, KIND_NAMES[report.kind]);
    this.kind.dataset.kind = report.kind;
    const held = report.kind === 'home' ? 'living here' : 'workers';
    let summary = `${report.taken} of ${report.places} ${held}`;
    if (report.shoppers > 0) summary += ` · ${report.shopping} of ${report.shoppers} shoppers`;
    set(this.summary, summary);
    this.showScore(report);
    this.showNeeds(report);
    this.showPeople(report);
    this.showTab(this.tab);
  }

  hide() {
    this.root.hidden = true;
    this.report = null;
    this.hovered = null;
  }

  focusTab(people: boolean) {
    this.showTab(people ? 'people' : 'needs');
    (people ? this.peopleTab : this.needsTab).focus();
  }

  private showTab(tab: 'needs' | 'people') {
    this.tab = tab;
    this.needsTab.setAttribute('aria-selected', String(tab === 'needs'));
    this.peopleTab.setAttribute('aria-selected', String(tab === 'people'));
    this.needsPart.hidden = tab !== 'needs';
    this.peoplePart.hidden = tab !== 'people';
    if (tab === 'needs') this.hover(null);
  }

  private showScore(report: Report) {
    const percent = Math.round(report.satisfaction * 100);
    const mood = percent >= 80 ? 'good' : percent >= 60 ? 'fair' : 'bad';
    this.score.dataset.mood = mood;
    this.ring.style.setProperty('--part', String(percent));
    set(this.percent, String(percent));
    set(this.verdict, { good: 'Satisfied', fair: 'Fairly satisfied', bad: 'Unhappy' }[mood]);
    const worst = report.needs.find(n => n.cost >= 0.005);
    const pending = report.needs.some(n => n.state === 'pending');
    if (!worst && (pending || !report.has_trip)) set(this.verdict, 'Waiting for trips');
    set(
      this.reason,
      worst ? `Costs it most: ${worst.title.toLowerCase()}, ${points(worst.cost)} points.`
        : pending ? 'No measured drive to work yet.'
        : !report.has_trip ? 'No completed trip yet.' : 'It has all it needs.',
    );
  }

  private showNeeds(report: Report) {
    const flow = report.takes.length > 0 || report.makes;
    this.flow.hidden = !flow;
    if (flow) {
      const takes = report.takes.length > 0 ? `Takes ${report.takes.join(' or ').toLowerCase()}` : '';
      const makes = report.makes ? `makes ${report.makes.toLowerCase()}` : '';
      set(this.flow, capital([takes, makes].filter(Boolean).join(', ')) + '.');
    }
    // Lines are made again only when they say something new, and the
    // button that had the keyboard keeps it.
    const key = JSON.stringify(report.needs.map((need) => [need.title, points(need.cost), need.why, need.focus, need.state]));
    if (key === this.shownNeeds) return;
    this.shownNeeds = key;
    const focused = this.needs.contains(document.activeElement) ? (document.activeElement as HTMLElement).dataset.need : null;
    this.needs.replaceChildren(
      ...report.needs.map((need) => {
        const state = need.state;
        const item = element('li', { className: `bp-need ${state}` });
        const dot = element('span', { className: 'bp-dot', textContent: { pending: '…', met: '✓', half: '~', unmet: '!' }[state] });
        dot.setAttribute('aria-hidden', 'true');
        const words = element('div');
        const title = element('div', { className: 'bp-need-title', textContent: need.title });
        const why = element('div', { className: 'bp-why', textContent: need.why });
        words.append(title, why);
        if (need.focus) {
          const [x, y] = need.focus;
          const look = element('button', { type: 'button', className: 'bp-look', ariaLabel: `Show where: ${need.title}` });
          look.dataset.need = need.title;
          look.append(searchIcon(), 'show');
          look.addEventListener('click', () => this.callbacks.goTo(x, y));
          why.append(' ', look);
          if (focused === need.title) queueMicrotask(() => look.focus());
        }
        if (need.fix) words.append(element('div', { className: 'bp-fix', textContent: need.fix }));
        const cost = element('span', {
          className: 'bp-cost',
          textContent: state === 'pending' ? '—' : state === 'met' ? 'ok' : `−${points(need.cost)}`,
        });
        item.append(dot, words, cost);
        return item;
      }),
    );
  }

  private showPeople(report: Report) {
    const home = report.kind === 'home';
    set(this.peopleTab, `${home ? 'Residents' : 'Workers'} ${report.people.length}`);
    const people = report.people;
    const drives = people.flatMap((person) => (person.drive === null ? [] : [person.drive]));
    const mean = drives.length > 0 ? drives.reduce((a, b) => a + b, 0) / drives.length : null;
    const tiles: [string, string][] = [
      home
        ? [`${people.filter((p) => p.works).length} / ${people.length}`, 'have a job']
        : [`${report.taken} / ${report.places}`, 'jobs filled'],
      [mean === null ? '—' : times(mean), 'drive to work'],
      home
        ? [String(people.filter((p) => p.driving).length), 'on the road']
        : [String(people.filter((p) => p.here).length), 'at work now'],
    ];
    const tileKey = JSON.stringify(tiles);
    if (this.stats.dataset.shown !== tileKey) {
      this.stats.dataset.shown = tileKey;
      this.stats.replaceChildren(
        ...tiles.map(([value, label]) => {
          const tile = element('div', { className: 'bp-stat' });
          tile.append(element('b', { textContent: value }), element('span', { textContent: label }));
          return tile;
        }),
      );
    }

    // Those worst off first, the first time each is shown; then each keeps
    // its row.
    const byId = new Map(people.map((person) => [person.id, person]));
    const shown = new Set(this.order);
    const fresh = people
      .filter((person) => !shown.has(person.id))
      .sort((a, b) => WORSE[b.feeling] - WORSE[a.feeling] || Number(b.stuck) - Number(a.stuck) || (b.drive ?? 0) - (a.drive ?? 0));
    this.order = [...this.order.filter((id) => byId.has(id)), ...fresh.map((person) => person.id)];
    for (const [id, row] of this.rows) {
      if (!byId.has(id)) {
        row.remove();
        this.rows.delete(id);
        if (this.hovered === id) this.hover(null);
      }
    }
    this.order.forEach((id, at) => {
      const row = this.rows.get(id) ?? this.row(id);
      this.fill(row, byId.get(id)!);
      if (this.people.children[at] !== row) this.people.insertBefore(row, this.people.children[at] ?? null);
    });
    this.empty.hidden = people.length > 0;
    set(this.empty, home ? 'Nobody lives here yet.' : 'Nobody works here yet.');
  }

  /** A new row for the person `id`, which opens them when clicked. */
  private row(id: string): HTMLLIElement {
    const row = element('li', { className: 'bp-person' });
    const open = element('button', { type: 'button', className: 'bp-open' });
    open.addEventListener('click', () => this.callbacks.pick(id));
    open.addEventListener('focus', () => this.hover(id));
    open.addEventListener('blur', () => this.hover(null));
    row.addEventListener('pointerenter', () => this.hover(id));
    row.append(open);
    this.rows.set(id, row);
    return row;
  }

  private fill(row: HTMLLIElement, person: PersonLine) {
    const key = JSON.stringify([person.name, person.doing, person.stuck, person.drive?.toFixed(1), person.feeling, person.letter]);
    if (row.dataset.shown === key) return;
    row.dataset.shown = key;
    const open = row.firstElementChild as HTMLButtonElement;
    const initial = element('span', { className: 'bp-initial', textContent: person.name[0] });
    initial.dataset.letter = String(person.name.charCodeAt(0) % 5);
    const words = element('span', { className: 'bp-who' });
    const name = element('span', { className: 'bp-name', textContent: person.name });
    if (person.letter) name.append(element('span', { className: 'bp-letter', textContent: 'letter' }));
    const doing = element('span', { className: `bp-doing${person.stuck ? ' stuck' : ''}`, textContent: person.doing });
    words.append(name, doing);
    const drive = element('span', {
      className: `bp-drive ${driveClass(person.drive)}`,
      textContent: person.drive === null ? '—' : times(person.drive),
      title: person.drive === null ? 'Has not driven to work yet' : 'Drive to work, as times as long as on empty roads',
    });
    const feeling = face(person.feeling);
    open.replaceChildren(initial, words, drive, feeling);
    const drives = person.drive === null ? '' : ` Drive to work: ${times(person.drive)} as long as on empty roads.`;
    open.ariaLabel = `${person.name}. ${FEELING_NAMES[person.feeling]}. ${person.doing}${drives}`;
  }

  private hover(id: string | null) {
    if (this.hovered === id) return;
    if (this.hovered) this.rows.get(this.hovered)?.classList.remove('lit');
    this.hovered = id;
    if (id) this.rows.get(id)?.classList.add('lit');
  }
}

/** A share of satisfaction as whole points out of 100. */
function points(cost: number): number {
  return Math.round(cost * 100);
}
