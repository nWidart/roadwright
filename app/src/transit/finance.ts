import type { Sim } from '../pkg/sim_wasm.js';

export interface Ledger {
  roads: number;
  fares: number;
  funding: number;
  costs: number;
  purchases: number;
  deliveries: number;
  grants: number;
  letters: number;
}

export interface Finances {
  cash: number;
  free: boolean;
  price: number;
  daily: number;
  fare: number;
  baseFunding: number;
  midnight: {
    base: number;
    workers: number;
    toll: number;
    residential: number;
    commercial: number;
    maintenance: number;
    relief: number;
  } | null;
  funding: number;
  owned: number;
  available: number;
  running: number;
  unfunded: number;
  today: Ledger;
  last: Ledger | null;
}

export const finances = (sim: Sim): Finances => JSON.parse(sim.bus_finances());

export function dollars(amount: number) {
  return (amount < 0 ? '−$' : '$') + Math.abs(amount).toLocaleString();
}

export const signed = (amount: number) => (amount > 0 ? '+' : '') + dollars(amount);

export const result = (day: Ledger) => day.fares + day.funding - day.costs;

// Match the daily statement. Relief, construction and rewards affect cash separately.
export const dailyResult = (earned: number, maintenance: number, last: Ledger | null) =>
  earned - maintenance + (last ? last.deliveries + result(last) : 0);

export const cashChange = (day: Ledger) =>
  day.deliveries + day.letters + day.grants + result(day) - day.purchases - day.roads;

// A paused line reserves no buses. Requote it when the player resumes.
export function quote(f: Finances, size: number, assigned = 0, daily = size * f.daily, generated = false) {
  const extra = Math.max(0, size - assigned);
  const reuse = Math.min(extra, f.available);
  const buy = extra - reuse;
  const price = f.free ? 0 : buy * f.price;
  const left = f.cash - price;
  const changes = [
    reuse && 'Use ' + reuse + ' available',
    buy && 'Buy ' + buy,
    size < assigned && 'Release ' + (assigned - size),
  ].filter(Boolean).join(' · ');
  const best = Math.ceil(daily / (f.fare + f.funding));
  const slow = Math.ceil(daily / (f.fare + f.baseFunding));
  const range = best === slow ? String(best) : best + '–' + slow;
  const total = left < 0 ? dollars(-left) + ' short' : dollars(left) + ' left';
  return {
    price, changes, short: price > 0 && left < 0,
    payment: price ? dollars(price) + ' now · ' + total : 'No purchase',
    onSave: price ? dollars(price) + ' on save · ' + total : 'No purchase',
    service: dollars(daily) + '/day · ' + range + (generated ? ' direct commutes' : ' direct trips') + ' to break even',
  };
}
