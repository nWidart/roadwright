type Point = [number, number];

export interface Site {
  at: Point;
  home: boolean;
  access: number[];
  live: number[];
}

interface Marker {
  at: Point;
  home: boolean;
  count: number;
}

export interface Corridor {
  key: string;
  from: Marker;
  to: Marker;
  home: Point;
  work: Point;
  count: number;
  band: number;
  members: Map<Site, number>;
}

// Keep opposite flows separate when grouping nearby homes and jobs.
function cell([x, y]: Point, size: number) {
  if (!size) return x + ',' + y;
  return Math.floor(x / size) + ',' + Math.floor(y / size);
}

export function survey(buildings: Float32Array, workers: Int32Array, live: boolean, size = 100, filter = -1) {
  const sites = new Map<number, Site>();
  const flows = new Map<string, Corridor>();
  const counts = [0, 0, 0];
  const markers = new Map<string, Marker>();

  function marker(key: string, site: Site, include: boolean) {
    let m = markers.get(key);
    if (!m) {
      m = { at: [0, 0], home: site.home, count: 0 };
      markers.set(key, m);
    }
    if (include) add(m.at, site.at, ++m.count);
    return m;
  }

  function site(index: number, home: boolean, access: number, mode: number) {
    let place = sites.get(index);
    if (!place) {
      const at: Point = [buildings[index * 6], buildings[index * 6 + 1]];
      place = { at, home, access: [0, 0, 0], live: [0, 0, 0] };
      sites.set(index, place);
    }
    place.access[access]++;
    if (mode >= 0) place.live[mode]++;
    return place;
  }
  for (let i = 0; i < workers.length; i += 4) {
    const access = workers[i + 2], mode = workers[i + 3];
    const home = site(workers[i], true, access, mode);
    const work = site(workers[i + 1], false, access, mode);
    const band = live ? mode : access;
    if (band < 0) continue;
    counts[band]++;
    const a = 'h' + cell(home.at, size), b = 'w' + cell(work.at, size);
    const include = filter < 0 || filter === band;
    const from = marker(a, home, include), to = marker(b, work, include);
    const key = a + '/' + b + '/' + band;
    let flow = flows.get(key);
    if (!flow) {
      flow = { key, from, to, home: [0, 0], work: [0, 0], count: 0, band, members: new Map() };
      flows.set(key, flow);
    }
    flow.members.set(home, (flow.members.get(home) ?? 0) + 1);
    flow.members.set(work, (flow.members.get(work) ?? 0) + 1);
    flow.count++;
    add(flow.home, home.at, flow.count);
    add(flow.work, work.at, flow.count);
  }
  const corridors = [...flows.values()].sort((a, b) => b.count - a.count);
  return {
    counts, sites, corridors,
    markers: [...markers.values()].filter(m => m.count),
    groups: Int8Array.from(corridors, c => c.band),
  };
}

// Each worker has equal weight, even in a block of flats.
function add(mean: Point, at: Point, count: number) {
  mean[0] += (at[0] - mean[0]) / count;
  mean[1] += (at[1] - mean[1]) / count;
}
