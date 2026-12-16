import { pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';

export function report(base, head, before, after, names, video) {
  if (!names.length || new Set(names).size !== names.length) throw Error('Choose distinct screenshot names');
  const files = [];
  const lines = ['# Roadwright visual review', '', 'Before · ' + base, '', 'After · ' + head, ''];
  function image(side, name) {
    const path = './' + side + '/' + name + '.png';
    files.push(path);
    return '![' + side + ' ' + name + '](' + path + ')';
  }
  for (const name of names) {
    if (!/^[\w-]+$/.test(name) || !after.includes(name + '.png')) throw Error('Missing or invalid screenshot: ' + name);
    lines.push('## ' + name.replaceAll('-', ' '), '');
    if (before.includes(name + '.png')) {
      lines.push('| Before | After |', '| --- | --- |', '| ' + image('before', name) + ' | ' + image('after', name) + ' |');
    } else {
      lines.push('After only', '', image('after', name));
    }
    lines.push('');
  }
  if (video) {
    files.push('./gameplay.mp4');
    lines.push('## Gameplay after the change', '', '![Gameplay](./gameplay.mp4)', '');
  }
  return { body: lines.join('\n'), files };
}

export function publishArgs(pr, current, { head, files }) {
  if (head !== current) throw Error('HEAD changed. Capture again.');
  if (!files.every(file => /^\.\/(?:(?:before|after)\/[\w-]+\.png|gameplay\.mp4)$/.test(file))) {
    throw Error('Invalid media path');
  }
  return ['pr-artifact', 'publish', pr, '--name', 'visual-review',
    '--body-file', 'review.md', '--commit', head, ...files.flatMap(path => ['--attach', path])];
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [action, ...args] = process.argv.slice(2);
  if (action === 'prepare') {
    const [base, head, mode, ...names] = args;
    const { body, files } = report(base, head, readdirSync('before'), readdirSync('after'), names, mode === 'video');
    writeFileSync('review.md', body);
    writeFileSync('media.json', JSON.stringify({ head, files }));
  } else if (action === 'publish') {
    const [pr] = args;
    const media = JSON.parse(readFileSync('media.json'));
    const current = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
    execFileSync('gh', publishArgs(pr, current, media), { stdio: 'inherit' });
  }
}
