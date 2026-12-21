import { element, find, setText } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';

interface Peak {
  day: number;
  time: string;
  node: number | null;
  x: number;
  y: number;
  approach: string;
  exit: string;
  lane: number;
  queue: number;
}

interface Report {
  peak: Peak | null;
  original: Peak | null;
  loads: number;
  recent: boolean;
  repair: null | {
    matched: number;
    slower: number;
    missing: number;
    new: number;
    unmatched: number;
    used: number;
    used_faster: number;
  };
}

function read(sim: Sim): Report {
  return JSON.parse(sim.road_report());
}

function describe(p: Peak) {
  return `Day ${p.day} at ${p.time} · ${p.queue} queued from ${p.approach} to ${p.exit} · lane ${p.lane}`;
}

export function roadReport(
  sim: Sim, openStats: () => void, locate: (x: number, y: number, node?: number) => void,
) {
  const panel = element('details', { id: 'road-report', hidden: true });
  const title = element('summary', { textContent: 'Road changes and queues' });
  const counts = element('p');
  const users = element('p');
  const loads = element('p');
  panel.append(title, counts, users);
  find('#impact').after(panel);

  function peakButton(key: 'original' | 'peak', label: string) {
    const button = element('button', { type: 'button' });
    panel.append(button);
    button.onclick = () => {
      // A split or demolition can happen between refresh and click.
      const peak = read(sim)[key];
      if (peak) locate(peak.x, peak.y, sim.road_drawing() ? undefined : peak.node ?? undefined);
    };
    return (report: Report) => {
      const peak = report[key];
      button.hidden = !peak;
      if (peak) setText(button, `${label} · ${describe(peak)} · ${peak.node === null ? 'Show former location' : 'Open lanes'}`);
    };
  }
  const original = peakButton('original', 'Before edit');
  const latest = peakButton('peak', 'Last rush');
  panel.append(loads);

  function refresh() {
    if (find('#stats').hidden) return;
    const report = read(sim);
    const r = report.repair;
    panel.hidden = !r && !report.peak && !report.original && !report.loads;
    if (!panel.open) return;
    counts.hidden = users.hidden = !r;
    if (r) {
      const recovery = r.missing ? ' Check Trip access for gaps. After a repair, wait for the next shift to see who returns.' : '';
      setText(counts, `Townwide · ${r.slower} slower · ${r.missing} missing · ${r.new} new · ${r.unmatched} changed home or job. Only repeat trips count in both averages.${recovery}`);
      setText(users, `${r.used} of ${r.matched} repeat commuters drove on the edited roads. ${r.used_faster} were faster.`);
    }
    original(report);
    latest(report);
    setText(loads, `${report.loads} loads delivered last day.`);
  }
  panel.ontoggle = refresh;

  function daily() {
    const report = read(sim);
    if (report.recent && report.repair) {
      const { matched, used } = report.repair;
      const change = sim.commute_change();
      return matched ? `Townwide · ${change}. ${used} of ${matched} drove on the edited roads.` : change;
    }
    if (report.peak) return describe(report.peak);
    return report.loads ? `${report.loads} loads delivered today.` : '';
  }

  function show() {
    openStats();
    find('#overview-button').click();
    panel.open = true;
    refresh();
    title.focus({ preventScroll: true });
    panel.scrollIntoView({ block: 'nearest' });
  }

  return { refresh, daily, show };
}
