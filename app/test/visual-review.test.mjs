import test from 'node:test';
import assert from 'node:assert/strict';
import { report, publishArgs } from '../../tools/visual-review.mjs';

const base = '1'.repeat(40);
const head = '2'.repeat(40);

test('pair screenshots by name, mark new states and attach only selected media', () => {
  const { body, files } = report(base, head, ['undo.png', 'old.png'], ['new.png', 'undo.png'], ['undo', 'new'], true);
  assert.deepEqual(files, ['./before/undo.png', './after/undo.png', './after/new.png', './gameplay.mp4']);
  for (const file of files) assert.ok(body.includes(file));
  assert.match(body, /After only/);
  assert.ok(body.includes(base) && body.includes(head));
});

test('reject missing or unsafe selections and omit video for stills', () => {
  for (const names of [[], ['missing'], ['../secret'], ['a', 'a']]) {
    assert.throws(() => report(base, head, [], ['a.png', '../secret.png'], names, false));
  }
  assert.deepEqual(report(base, head, [], ['a.png'], ['a'], false).files, ['./after/a.png']);
});

test('publish only the recorded commit and local review media', () => {
  const media = { head, files: ['./after/a.png', './gameplay.mp4'] };
  assert.throws(() => publishArgs('12', base, media), /HEAD changed/);
  assert.throws(() => publishArgs('12', head, { head, files: ['./after/../../private.png'] }), /Invalid media/);
  assert.deepEqual(publishArgs('12', head, media), [
    'pr-artifact', 'publish', '12', '--name', 'visual-review', '--body-file', 'review.md',
    '--commit', head, '--attach', './after/a.png', '--attach', './gameplay.mp4',
  ]);
});
