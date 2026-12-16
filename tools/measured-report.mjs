// Keep the gap between runs out of the frame distribution.
export function frames(runs) {
  const ms = runs.flatMap(times => {
    if (times.length < 2) throw Error('Missing frames');
    return times.slice(1).map((t, i) => t - times[i]);
  }).sort((a, b) => a - b);
  if (!ms.length || ms.some(t => !Number.isFinite(t) || t <= 0)) throw Error('Invalid frame interval');
  const percentile = p => ms[Math.ceil(p * ms.length) - 1];
  return [ms.length, percentile(.5), percentile(.95), percentile(.99), 100 * ms.filter(t => t > 50).length / ms.length];
}

// No roads are edited during the soak, so lane order stays fixed.
export function queues() {
  const streak = [];
  return delays => {
    let longest = 0;
    delays.forEach((delay, lane) => {
      streak[lane] = delay >= 30 ? (streak[lane] ?? 0) + 1 : 0;
      longest = Math.max(longest, streak[lane]);
    });
    return longest;
  };
}

const mean = values => values.reduce((a, b) => a + b, 0) / values.length;
const number = n => n.toFixed(2);
export function compare(before, after) {
  if (!before.length || before.length !== after.length || ![...before, ...after].every(Number.isFinite)) {
    throw Error('Incomplete comparison');
  }
  const a = mean(before), b = mean(after);
  return number(a) + ' → ' + number(b) + ' (' + (b > a ? '+' : '') + number(b - a) + ')';
}

function table(labels, rows) {
  const cells = (tag, row) => row.map(value => '<' + tag + '>' + value + '</' + tag + '>').join('');
  return '<table><thead><tr>' + cells('th', labels) + '</tr></thead><tbody>' +
    rows.map(row => '<tr>' + cells('td', row) + '</tr>').join('') + '</tbody></table>';
}

export function saveReport(checks) {
  return table(['Synthetic check', 'Result'], Object.entries(checks)) +
    '<p>Cloud requests are intercepted. Swift runs on the Mac host. No live accounts or physical devices are tested.</p>';
}

export function performanceReport(before, after) {
  const scenes = ['paused', 'normal', 'pan', 'fastest', 'traffic', 'access', 'logistics', 'none',
    'usage', 'congestion', 'mood', 'noise', 'air', 'traffic zoom'];
  function stats(runs, scene) {
    const keys = scene === 'normal' ? [1, 2, 3, 4, 5].map(i => 'normal' + i) : [scene];
    return frames(runs.flatMap(run => keys.map(key => run[key].samples)));
  }
  if (!before.length || before.length !== after.length) throw Error('Unequal benchmark runs');
  const data = scenes.map(scene => [scene, stats(before, scene), stats(after, scene)]);
  const max = Math.max(...data.flatMap(([, a, b]) => [a[2], b[2]]));
  const rows = data.map(([scene, a, b]) => {
    const bars = '<svg width="100" height="22">' +
      '<rect width="' + 100 * a[2] / max + '" height="9" fill="#c46324"/>' +
      '<rect y="12" width="' + 100 * b[2] / max + '" height="9" fill="#00847e"/></svg>';
    return [scene, bars, a[0] + ' → ' + b[0], ...a.slice(1).map((value, i) => compare([value], [b[i + 1]]))];
  });
  return '<p>Alderhaven · 1440 × 900 at 2× density · muted Chromium · ' + before.length +
    ' runs per revision. Frame intervals pooled by scene. Lower times are better. Results vary with machine load.</p>' +
    table(['Scene', 'p95 · base above branch', 'Intervals', 'Median ms', 'p95 ms', 'p99 ms', 'Over 50 ms (%)'], rows);
}

const metrics = {
  people: 'Residents', drive: 'Drive time (s)', happiness: 'Happiness (%)',
  workers: 'On-time workers', deliveries: 'Deliveries', rides: 'Bus rides',
  flow: 'Flow (%)', delay: 'Peak lane delay (s)', jam: 'Longest jam streak (s)',
};

function plot(a, b) {
  const values = [...a, ...b].filter(v => v !== null);
  if (!values.length) return 'Pending';
  const low = Math.min(...values), span = Math.max(...values) - low;
  function line(series, color) {
    let move = true, path = '';
    series.forEach((v, i) => {
      if (v === null) { move = true; return; }
      const y = span ? 38 - 36 * (v - low) / span : 20;
      path += (move ? 'M' : 'L') + i * 4 + ',' + y.toFixed(1);
      move = false;
    });
    return '<path fill="none" stroke="' + color + '" stroke-width="2" d="' + path + '"/>';
  }
  return '<svg width="200" height="40" viewBox="-2 0 200 40">' + line(a, '#c46324') + line(b, '#00847e') + '</svg>';
}

export function trafficReport(before, after) {
  if (before.length !== 50 || after.length !== 50) throw Error('Expected 50 days');
  function row(label, read) {
    const a = before.map(read), b = after.map(read);
    const measured = a.map((v, i) => v !== null && b[i] !== null);
    const paired = series => series.filter((_, i) => measured[i]);
    const count = paired(a).length;
    const peak = series => series.every(v => v === null) ? 'Pending' : number(Math.max(...series.filter(v => v !== null)));
    return [label, count ? compare(paired(a), paired(b)) : 'Pending', count + '/50',
      peak(a) + ' → ' + peak(b), plot(a, b)];
  }
  const labels = ['Measure', 'Daily mean', 'Paired days', 'Maximum', 'Days 1–50'];
  const rows = Object.entries(metrics).map(([key, label]) => row(label, day => day[key]));
  const hours = Array.from({ length: 24 }, (_, hour) => row(hour + ':00', day => day.hourly[hour]));
  return table(labels, rows) + '<details><summary>Hourly flow (%)</summary>' + table(labels, hours) + '</details>';
}

export function document(title, base, head, body) {
  return `<!doctype html><html lang="en"><meta charset="utf-8"><title>${title}</title>
<style>
body{font:15px/1.5 system-ui;color:#173946;background:#fff;margin:3%}
table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}
th,td{text-align:left;padding:8px;border-bottom:1px solid #d5e4e6}
th{background:#e5f3ef}tr:nth-child(even){background:#f6faf9}
td:first-child{font-weight:600}svg{vertical-align:middle}
</style><h1>${title}</h1><p>Base → branch (change) · <code>${base}</code> → <code>${head}</code></p>
${body}</html>`;
}
