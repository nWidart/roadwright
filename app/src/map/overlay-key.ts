import { button, element, find, setText } from '../dom';
import { hex } from '../theme';
import { layers, liveModes, type Layer } from './overlay-bands';

export class OverlayKey {
  private key = find('#overlay-key');
  private total = find('#overlay-total');
  private hint = find('#overlay-hint');
  private all = find('#overlay-all');
  private next = find<HTMLButtonElement>('#overlay-next');
  private items: { control: HTMLButtonElement; count: HTMLElement; share: HTMLElement }[] = [];
  private groups: Int8Array = new Int8Array();
  private last = -1;
  private demand = find('#demand-key');
  live = false;
  filter = -1;
  locate?: (x: number, y: number) => void;

  constructor(private redraw: () => void, position: (index: number) => { x: number; y: number } | undefined) {
    this.demand.querySelectorAll('button').forEach((tab, i) => {
      tab.onclick = () => {
        this.show('demand', i === 1);
        this.redraw();
      };
    });
    this.all.onclick = () => {
      this.items[this.filter].control.focus();
      this.select(-1);
      this.redraw();
    };
    this.next.onclick = () => {
      let match = this.groups.indexOf(this.filter, this.last + 1);
      if (match < 0) match = this.groups.indexOf(this.filter);
      if (match < 0) return;
      this.last = match;
      const point = position(match);
      if (!point) return;
      this.locate?.(point.x, point.y);
    };
  }

  private select(index: number) {
    this.filter = index;
    this.key.toggleAttribute('data-filtered', index >= 0);
    this.last = -1;
    this.items.forEach(({ control }, i) => control.ariaPressed = String(index === i));
    this.hint.hidden = index >= 0;
    this.next.hidden = this.all.hidden = index < 0;
  }

  show(layer: Layer | 'none', live = false, generated = false) {
    this.live = live;
    this.demand.hidden = find('#demand-detail').hidden = layer !== 'demand';
    this.demand.querySelectorAll('button').forEach((tab, i) => {
      tab.ariaPressed = String(layer === 'demand' && live === (i === 1));
    });
    this.key.hidden = layer === 'none';
    find('#overlay-panel').hidden = this.key.hidden && find('#overlay-menu').hidden;
    if (layer === 'none') return;
    setText(this.hint, layer === 'demand' ? 'Pick a colour to trace one commute'
      : layer === 'logistics' ? 'Select a building to see its links. Deliveries tracked since loading.'
      : 'Pick a colour to isolate it');
    if (generated && (layer === 'noise' || layer === 'air')) this.key.dataset.field = layer;
    else delete this.key.dataset.field;
    this.items = (live ? liveModes : layers[layer].bands).map(({ color, label }, index) => {
      const control = button('', '', () => {
        this.select(index === this.filter ? -1 : index);
        this.redraw();
      });
      const swatch = element('i');
      const count = element('strong');
      const share = element('span');
      swatch.style.background = share.style.background = hex(color);
      control.append(swatch, label, count);
      return { control, count, share };
    });
    find('#overlay-bands').replaceChildren(...this.items.map(item => item.control));
    find('#overlay-share').replaceChildren(...this.items.map(item => item.share));
    this.select(-1);
  }

  fieldHint(layer: 'air' | 'noise', active: boolean) {
    const hint = layer === 'air'
      ? (active ? 'Amber to red · air pollution up to 45%' : 'No air pollution sources in town yet.')
      : (active ? 'Purple · estimated noise up to 35%' : 'No noisy buildings or traffic in town yet.');
    setText(this.hint, hint);
  }

  update(layer: Layer, groups: Int8Array, counts: number[], title = layers[layer].title) {
    const { unit } = layers[layer];
    const total = counts.reduce((sum, n) => sum + n, 0);
    setText(find('#overlay-title'), title);
    setText(this.total, `${total.toLocaleString()} ${total === 1 ? unit.slice(0, -1) : unit}`);
    this.items.forEach(({ count, share }, i) => {
      setText(count, counts[i].toLocaleString());
      share.style.flexGrow = String(counts[i]);
    });
    this.groups = groups;
    if (this.filter >= 0) {
      this.next.disabled = !counts[this.filter];
      setText(this.next, this.next.disabled ? 'No matches' : 'Find next');
    }
  }
}
