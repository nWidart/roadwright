type Point = [number, number];

export function districtSize(zoom: number) {
  if (zoom < 0.1) return 1200;
  if (zoom < 0.2) return 600;
  if (zoom < 0.5) return 250;
  if (zoom < 1) return 100;
  return zoom < 1.8 ? 50 : 0;
}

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
  counts: number[];
  band: number;
}

export interface Corridor {
  key: string;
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
  // Even opposite corners of a focused group must be within one 100 m walk.
  const reach = Math.min(size, 100 / Math.SQRT2);

  function marker(key: string, site: Site, band: number) {
    let m = markers.get(key);
    if (!m) {
      m = { at: [0, 0], home: site.home, count: 0, counts: [0, 0, 0], band: 0 };
      markers.set(key, m);
    }
    add(m.at, site.at, ++m.count);
    m.counts[band]++;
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
    if (filter < 0 || filter === band) {
      marker('h' + cell(home.at, size), home, band);
      marker('w' + cell(work.at, size), work, band);
    }
    const key = cell(home.at, reach) + '/' + cell(work.at, reach) + '/' + band;
    let flow = flows.get(key);
    if (!flow) {
      // Trace a real commute. Its neighbours contribute to the count and markers.
      flow = { key, home: home.at, work: work.at, count: 0, band, members: new Map() };
      flows.set(key, flow);
    }
    flow.members.set(home, (flow.members.get(home) ?? 0) + 1);
    flow.members.set(work, (flow.members.get(work) ?? 0) + 1);
    flow.count++;
  }
  // Break ties in the order shown in the key.
  for (const m of markers.values()) m.band = m.counts.indexOf(Math.max(...m.counts));
  const corridors = [...flows.values()].sort((a, b) => b.count - a.count);
  return {
    counts, sites, corridors,
    markers: [...markers.values()],
    groups: Int8Array.from(corridors, c => c.band),
  };
}

// Each worker has equal weight, even in a block of flats.
function add(mean: Point, at: Point, count: number) {
  mean[0] += (at[0] - mean[0]) / count;
  mean[1] += (at[1] - mean[1]) / count;
}
