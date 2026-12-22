import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { document, performanceReport, saveReport, trafficReport } from './measured-report.mjs';

const [kind, action, folder, pr] = process.argv.slice(2);
const titles = { performance: 'Frame times', traffic: 'Rush hour over 50 days', saves: 'Save compatibility' };
if (!Object.hasOwn(titles, kind) || (action && (action !== 'publish' || !/^\d+$/.test(pr)))) {
  throw Error('Run bun tools/measured-review.mjs performance|traffic|saves [publish <folder> <PR number>]');
}
const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim();
const head = git('rev-parse', 'HEAD');
const base = git('merge-base', 'origin/main', head);
const json = path => JSON.parse(readFileSync(path));
const name = kind + '-review';
const file = name + '.html';
if (action) {
  const record = json(resolve(folder, 'revision.json'));
  if (record.head !== head || record.base !== base || record.kind !== kind) throw Error('Capture again for this revision');
  execFileSync('gh', ['pr-artifact', 'publish', pr, file, '--commit', head], { cwd: folder, stdio: 'inherit' });
  process.exit(0);
}

mkdirSync('target', { recursive: true });
const out = mkdtempSync(resolve('target', name + '-'));
const source = out + '/source';
const before = out + '/before', after = out + '/after';
const options = { cwd: source, stdio: 'inherit', env: { ...process.env, CI: '1', ROADWRIGHT_AUDIO: '0' } };
const run = (cmd, ...args) => execFileSync(cmd, args, options);
const checks = {};
function check(label, cmd, ...args) {
  console.log(label);
  if (spawnSync(cmd, args, options).status === 0) checks[label] = 'Passed';
  else {
    checks[label] = 'Failed';
    process.exitCode = 1;
  }
}

function measure(revision, dir) {
  mkdirSync(dir);
  mkdirSync(source);
  git('archive', '--output=' + out + '/snapshot.tar', revision);
  run('tar', '-xf', out + '/snapshot.tar');
  // Use one harness and the same base towns on both sides.
  if (dir === before) {
    for (const tool of ['measure-town', 'measured-report', 'measure-performance', 'benchmark']) {
      writeFileSync(source + '/tools/' + tool + '.mjs', git('show', head + ':tools/' + tool + '.mjs'));
    }
  }
  const towns = 'app/src/towns/playtests/';
  for (const level of kind === 'performance' ? [100] : kind === 'traffic' ? [10, 25] : []) {
    const town = 'level-' + level + '.json';
    if (dir === before) copyFileSync(source + '/' + towns + town, out + '/' + town);
    else copyFileSync(out + '/' + town, source + '/' + towns + town);
  }
  run('bun', 'install', '--cwd', 'app', '--frozen-lockfile');
  run('bun', 'run', '--cwd', 'app', 'build');
  if (kind === 'performance') {
    execFileSync('bun', ['../tools/measure-performance.mjs', dir], { ...options, cwd: source + '/app' });
  } else if (kind === 'traffic') {
    run('bun', 'tools/measure-town.mjs', 'traffic', dir);
  } else if (dir === before) {
    run('bun', 'tools/measure-town.mjs', 'save', before);
  } else {
    check('Base saves · load, resume and reload five towns', 'bun', 'tools/measure-town.mjs', 'restore', before);
    check('Active save migration, named saves and recovery', 'bun', 'run', '--cwd', 'app', 'test', 'storage');
    check('Town copies, export and import in Chromium', 'bun', 'tools/browser-check.mjs', after, 'library');
    check('Cloud backup and restore · mock account', 'scripts/check-cloud.sh');
    check('Native and WASM replay · 16 days and 32 seeds', 'bun', 'scripts/replay.mjs');
    const swift = 'Browser ↔ Swift host round trip and iOS build';
    if (process.platform === 'darwin') check(swift, 'scripts/ios.sh');
    else checks[swift] = 'Not run';
  }
}

try {
  for (const [revision, dir] of [[base, before], [head, after]]) {
    measure(revision, dir);
    rmSync(source, { recursive: true });
  }
  let body;
  if (kind === 'performance') {
    const runs = dir => [1, 2].map(n => json(dir + '/' + n + '/frames.json'));
    body = performanceReport(runs(before), runs(after));
  } else if (kind === 'traffic') {
    body = '<p>Orange shows the base and teal the branch. Each row has its own scale. Equal lines overlap. ' +
      'Samples start at the saved hour. Flow measures traffic independently of mission completion. ' +
      'A jam counts consecutive seconds with at least 30 seconds of delay on the same lane, including across days.</p>';
    for (const [level, town] of [[10, 'Cloverbank'], [25, 'Millwater']]) {
      const days = dir => json(dir + '/level-' + level + '.json');
      body += '<h2>' + town + '</h2>' + trafficReport(days(before), days(after));
    }
  } else body = saveReport(checks);
  writeFileSync(out + '/' + file, document(titles[kind], base, head, body));
  writeFileSync(out + '/revision.json', JSON.stringify({ kind, base, head }));
  console.log('Inspect ' + out + '/' + file);
} finally {
  rmSync(source, { recursive: true, force: true });
  rmSync(out + '/snapshot.tar', { force: true });
}
