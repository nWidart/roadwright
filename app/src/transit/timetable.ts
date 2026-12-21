export type Period = [startHour: number, buses: number];

export interface Service {
  fleet: number;
  interval: number;
  periods: Period[];
}

export const intervals = [5, 10, 20, 40];
export const peak = (periods: Period[]) => Math.max(...periods.map(p => p[1]));
export const gap = (seconds: number, buses: number, interval: number) =>
  buses ? Math.max(interval, seconds / buses) : 0;

// The town clock advances six minutes per simulation second.
export function duration(seconds: number) {
  const minutes = Math.round(seconds * 6);
  if (minutes < 60) return minutes + ' min';
  return Math.floor(minutes / 60) + ' h' + (minutes % 60 ? ' ' + minutes % 60 + ' min' : '');
}

// The route choice model adds half the departure gap to each ride.
export function waitEstimate(seconds: number, fleet: number, interval: number, periods: Period[]) {
  const counts = periods.length ? periods.map(([, count]) => count) : [fleet];
  const waits = counts.filter(n => n > 0).map(n => gap(seconds, n, interval) / 2);
  if (!waits.length) return null;
  const fast = duration(Math.min(...waits));
  const slow = duration(Math.max(...waits));
  return fast === slow ? fast : fast + '–' + slow;
}

export function time(minutes: number) {
  const m = Math.round(minutes) % 1440;
  return String(Math.floor(m / 60)).padStart(2, '0') + ':' + String(m % 60).padStart(2, '0');
}

export function periodAt(periods: Period[], hour: number) {
  const next = periods.findIndex(([start]) => start > hour);
  return next <= 0 ? periods.length - 1 : next - 1;
}

// Only used for a line with no service right now. A valid schedule
// always has at least one period with buses.
export function resumes(periods: Period[], hour: number) {
  const running = periods.filter(([, count]) => count > 0);
  return time((running.find(([start]) => start > hour) ?? running[0])[0] * 60);
}

export const end = (periods: Period[], i: number) => periods[i + 1]?.[0] ?? periods[0][0] + 24;

export function dailyCost(periods: Period[], fleet: number, daily: number) {
  if (!periods.length) return fleet * daily;
  return periods.reduce((total, [start, count], i) => total + count * (end(periods, i) - start), 0) * daily / 24;
}

// Keep spacing across periods and allow the previous buses to finish.
// For the return direction, skip vehicles withdrawn before turnaround.
export function departures(periods: Period[], seconds: number, interval: number, offset: number) {
  const trips: number[] = [];
  const ready: number[] = Array(peak(periods)).fill(0);
  let last = -Infinity;
  periods.forEach(([start, count], i) => {
    if (!count) return;
    const spacing = gap(seconds, count, interval) * 6;
    while (true) {
      const t = Math.max(start * 60, last + spacing, Math.min(...ready.slice(0, count)));
      if (t >= end(periods, i) * 60) break;
      const bus = ready.findIndex(at => at <= t);
      ready[bus] = t + seconds * 6;
      last = t;
      const turn = t + offset * 6;
      if (periods.every(([h, n]) => {
        const boundary = h * 60;
        const next = boundary + 1440 * (1 + Math.floor((t - boundary) / 1440));
        return bus < n || turn < next;
      })) trips.push(turn);
    }
  });
  return trips;
}
